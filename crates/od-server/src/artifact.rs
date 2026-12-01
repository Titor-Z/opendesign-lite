//! `GET /api/projects/:projectId/critique/:runId/artifact` 的决策部分。
//!
//! 一比一移植上游 `apps/daemon/src/critique/artifact-handler.ts`：跨项目泄漏
//! 一律用 404（而不是 403，避免泄漏「别的项目里有这个 run」），路径必须落在
//! artifacts 根内，超过上限直接 404，MIME 由扩展名决定。

use std::path::{Component, Path, PathBuf};

use crate::store::CritiqueRunRow;

/// 默认响应上限（与上游一致）。
pub const DEFAULT_RESPONSE_CAP_BYTES: u64 = 4 * 1024 * 1024;

/// 一次产物请求的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactOutcome {
    /// 参数缺失。
    BadRequest {
        /// 错误码。
        code: &'static str,
        /// 错误消息。
        message: &'static str,
    },
    /// 找不到（行不存在、跨项目、无路径、越界、超限、不是普通文件）。
    NotFound {
        /// 错误码。
        code: &'static str,
        /// 错误消息。
        message: &'static str,
        /// 仅「行没有产物」这一种会带上当前状态。
        current_status: Option<String>,
    },
    /// 命中磁盘上的文件。
    File {
        /// 已解析的绝对路径。
        path: PathBuf,
        /// 响应类型。
        content_type: &'static str,
    },
}

/// 扩展名 → 响应类型。与上游 `mimeForExtension` 保持同样的覆盖面。
pub fn mime_for_extension(extension: &str) -> &'static str {
    match extension.to_ascii_lowercase().as_str() {
        ".html" | ".htm" => "text/html; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".js" | ".mjs" => "text/javascript; charset=utf-8",
        ".json" | ".map" => "application/json; charset=utf-8",
        ".md" | ".txt" => "text/plain; charset=utf-8",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".pdf" => "application/pdf",
        ".wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// 判断 `path` 是否落在 `root` 之内（不含等于 root 本身）。
fn is_inside(root: &Path, path: &Path) -> bool {
    if path == root {
        return false;
    }
    path.starts_with(root)
        && path
            .components()
            .all(|component| !matches!(component, Component::ParentDir))
}

/// 超限判断：上游只有 `size > cap` 才算超。
pub fn exceeds_cap(size: u64, cap: u64) -> bool {
    size > cap
}

/// 解析一次产物请求。
///
/// * `root`：artifacts 根目录（调用方保证已解析成绝对路径）。
/// * `row`：数据库里的行；`None` 表示不存在。
/// * `size_of`：给定路径返回文件字节数（不存在返回 `None`）。
pub fn resolve_artifact(
    root: &Path,
    row: Option<&CritiqueRunRow>,
    project_id: &str,
    run_id: &str,
    cap: u64,
    size_of: &dyn Fn(&Path) -> Option<u64>,
) -> ArtifactOutcome {
    let project_id = project_id.trim();
    let run_id = run_id.trim();
    if project_id.is_empty() || run_id.is_empty() {
        return ArtifactOutcome::BadRequest {
            code: "BAD_REQUEST",
            message: "projectId and runId are required",
        };
    }

    // 跨项目泄漏防护：不存在与不属于本项目给同一个 404。
    let Some(row) = row else {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique run not found",
            current_status: None,
        };
    };
    if row.project_id != project_id || row.id != run_id {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique run not found",
            current_status: None,
        };
    }

    let Some(artifact_path) = row.artifact_path.as_deref() else {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique run has no persisted artifact",
            current_status: Some(row.status.clone()),
        };
    };

    let resolved = PathBuf::from(artifact_path);
    if !is_inside(root, &resolved) {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique artifact not found",
            current_status: None,
        };
    }

    let Some(size) = size_of(&resolved) else {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique artifact not found",
            current_status: None,
        };
    };
    if exceeds_cap(size, cap) {
        return ArtifactOutcome::NotFound {
            code: "NOT_FOUND",
            message: "critique artifact exceeds response cap",
            current_status: None,
        };
    }

    let extension = resolved
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    ArtifactOutcome::File {
        content_type: mime_for_extension(&extension),
        path: resolved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(project: &str, artifact: Option<&str>, status: &str) -> CritiqueRunRow {
        CritiqueRunRow {
            id: "run1".to_string(),
            project_id: project.to_string(),
            conversation_id: None,
            artifact_path: artifact.map(|value| value.to_string()),
            status: status.to_string(),
            score: None,
            rounds: serde_json::json!([]),
            transcript_path: None,
            protocol_version: 1,
            created_at: 0,
            updated_at: 0,
        }
    }

    fn root() -> PathBuf {
        PathBuf::from("/srv/critique-artifacts")
    }

    fn exists(_: &Path) -> Option<u64> {
        Some(128)
    }

    #[test]
    fn missing_params_are_bad_request() {
        assert_eq!(
            resolve_artifact(&root(), None, " ", "run1", 1024, &exists),
            ArtifactOutcome::BadRequest {
                code: "BAD_REQUEST",
                message: "projectId and runId are required",
            }
        );
    }

    #[test]
    fn cross_project_lookup_is_404_not_403() {
        let row = row("p2", Some("/srv/critique-artifacts/p2/a.md"), "shipped");
        assert_eq!(
            resolve_artifact(&root(), Some(&row), "p1", "run1", 1024, &exists),
            ArtifactOutcome::NotFound {
                code: "NOT_FOUND",
                message: "critique run not found",
                current_status: None,
            }
        );
    }

    #[test]
    fn missing_artifact_reports_status() {
        let row = row("p1", None, "running");
        assert_eq!(
            resolve_artifact(&root(), Some(&row), "p1", "run1", 1024, &exists),
            ArtifactOutcome::NotFound {
                code: "NOT_FOUND",
                message: "critique run has no persisted artifact",
                current_status: Some("running".to_string()),
            }
        );
    }

    #[test]
    fn path_outside_root_is_refused() {
        let row = row("p1", Some("/etc/passwd"), "shipped");
        assert_eq!(
            resolve_artifact(&root(), Some(&row), "p1", "run1", 1024, &exists),
            ArtifactOutcome::NotFound {
                code: "NOT_FOUND",
                message: "critique artifact not found",
                current_status: None,
            }
        );
    }

    #[test]
    fn oversize_is_404_with_its_own_message() {
        let row = row("p1", Some("/srv/critique-artifacts/p1/a.md"), "shipped");
        let huge = |_: &Path| Some(2048);
        assert_eq!(
            resolve_artifact(&root(), Some(&row), "p1", "run1", 1024, &huge),
            ArtifactOutcome::NotFound {
                code: "NOT_FOUND",
                message: "critique artifact exceeds response cap",
                current_status: None,
            }
        );
    }

    #[test]
    fn hit_reports_content_type() {
        let row = row("p1", Some("/srv/critique-artifacts/p1/a.md"), "shipped");
        match resolve_artifact(&root(), Some(&row), "p1", "run1", 1024, &exists) {
            ArtifactOutcome::File { content_type, path } => {
                assert_eq!(content_type, "text/plain; charset=utf-8");
                assert_eq!(path, PathBuf::from("/srv/critique-artifacts/p1/a.md"));
            }
            other => panic!("应当命中，实际 {other:?}"),
        }
    }

    #[test]
    fn cap_boundary_is_inclusive() {
        assert!(!exceeds_cap(1024, 1024));
        assert!(exceeds_cap(1025, 1024));
    }
}
