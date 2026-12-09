//! 宿主工具：`GET /api/editors` 与 `POST /api/projects/:id/open-in`。
//!
//! 对齐上游 `apps/daemon/src/routes/host-tools.ts`：
//! * 目录是**声明式清单**（id/label/icon/命令），按平台过滤；
//! * `available` 由请求时的 `PATH` 探测决定，命中时回 `resolvedPath`；
//! * `open-in` 先校验 `editorId`/平台/项目存在，再以项目目录为唯一参数启动，
//!   响应 `{ ok, editorId, path }`；未安装回 409 `EDITOR_NOT_AVAILABLE`。

use std::process::Command;

use serde_json::{Value, json};

/// 一个可打开项目的宿主程序。
pub struct Editor {
    /// 稳定 id（前端按它发请求）。
    pub id: &'static str,
    /// 展示名。
    pub label: &'static str,
    /// 图标名（前端图标集）。
    pub icon: &'static str,
    /// 命令行 shim 名（探测对象）。
    pub command: &'static str,
    /// 限定平台；`None` 表示全平台。
    pub platforms: Option<&'static [&'static str]>,
}

/// 上游清单里与本地平台相关的条目（顺序即上游顺序）。
const CATALOGUE: [Editor; 9] = [
    Editor { id: "cursor", label: "Cursor", icon: "sparkles", command: "cursor", platforms: None },
    Editor { id: "vscode", label: "VS Code", icon: "file-code", command: "code", platforms: None },
    Editor { id: "windsurf", label: "Windsurf", icon: "sparkles", command: "windsurf", platforms: None },
    Editor { id: "zed", label: "Zed", icon: "edit", command: "zed", platforms: None },
    Editor { id: "qoder", label: "Qoder", icon: "sparkles", command: "qoder", platforms: None },
    Editor { id: "antigravity", label: "Antigravity", icon: "orbit", command: "antigravity", platforms: None },
    Editor { id: "webstorm", label: "WebStorm", icon: "edit", command: "webstorm", platforms: None },
    Editor { id: "idea", label: "IntelliJ IDEA", icon: "edit", command: "idea", platforms: None },
    Editor { id: "explorer", label: "Explorer", icon: "folder", command: "explorer", platforms: Some(&["win32"]) },
];

/// 当前平台名（与上游 `currentPlatform()` 同名同值）。
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        "linux" => "linux",
        _ => "unknown",
    }
}

/// 该条目是否适用于当前平台。
fn applicable(editor: &Editor) -> bool {
    editor
        .platforms
        .is_none_or(|platforms| platforms.contains(&platform()))
}

/// 在 `PATH` 上探测命令（Windows 试 `.exe/.cmd/.bat/''` 后缀，与上游一致）。
fn probe(command: &str) -> Option<String> {
    // PATH 走平台环境层：macOS/Linux 的 GUI 进程拿不到登录 shell 里的 PATH。
    let path = od_env::effective_path();
    // Windows 的 PATH 分隔符是 `;`，其它平台是 `:`。
    let separator = if cfg!(windows) { ';' } else { ':' };
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for directory in path.split(separator).filter(|entry| !entry.is_empty()) {
        for suffix in suffixes {
            // 用正斜杠拼接：上游是 `${dir}/${command}${suffix}`，回包的
            // `resolvedPath` 因此形如 `C:\\WINDOWS/explorer.exe`，逐字节对齐。
            let candidate = format!("{directory}/{command}{suffix}");
            if std::path::Path::new(&candidate).is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// `GET /api/editors` 的响应体。
pub fn editors_response() -> Value {
    let editors: Vec<Value> = CATALOGUE
        .iter()
        .filter(|editor| applicable(editor))
        .map(|editor| {
            let resolved = probe(editor.command);
            let mut body = json!({
                "id": editor.id,
                "label": editor.label,
                "icon": editor.icon,
                "available": resolved.is_some(),
            });
            if let Some(path) = resolved {
                body["resolvedPath"] = json!(path);
            }
            if let Some(platforms) = editor.platforms {
                body["platforms"] = json!(platforms);
            }
            body
        })
        .collect();
    json!({ "editors": editors, "platform": platform() })
}

/// `open-in` 的校验结果。
pub enum LaunchError {
    /// 请求体缺 `editorId`。
    MissingEditorId,
    /// 未知编辑器。
    UnknownEditor(String),
    /// 该编辑器不适用于当前平台（携带展示名）。
    WrongPlatform(&'static str),
    /// 未在本机安装（携带展示名）。
    NotInstalled(&'static str),
    /// 启动失败。
    LaunchFailed(String),
}

impl LaunchError {
    /// HTTP 状态码（与上游一致：400 / 409 / 500）。
    pub fn status(&self) -> u16 {
        match self {
            LaunchError::MissingEditorId | LaunchError::UnknownEditor(_) | LaunchError::WrongPlatform(_) => 400,
            LaunchError::NotInstalled(_) => 409,
            LaunchError::LaunchFailed(_) => 500,
        }
    }

    /// 错误码与消息（与上游 `sendApiError` 同形）。
    pub fn body(&self) -> Value {
        let (code, message) = match self {
            LaunchError::MissingEditorId => ("BAD_REQUEST", "editorId is required".to_string()),
            LaunchError::UnknownEditor(id) => ("BAD_REQUEST", format!("unknown editor: {id}")),
            LaunchError::WrongPlatform(label) => (
                "BAD_REQUEST",
                format!("{label} is not available on {}", platform()),
            ),
            LaunchError::NotInstalled(label) => ("EDITOR_NOT_AVAILABLE", format!("{label} is not installed")),
            LaunchError::LaunchFailed(message) => ("EDITOR_LAUNCH_FAILED", message.clone()),
        };
        json!({ "error": { "code": code, "message": message } })
    }
}

/// 校验并启动编辑器，返回响应体。
pub fn open_in(editor_id: &str, project_dir: &std::path::Path) -> Result<Value, LaunchError> {
    let trimmed = editor_id.trim();
    if trimmed.is_empty() {
        return Err(LaunchError::MissingEditorId);
    }
    let Some(editor) = CATALOGUE.iter().find(|editor| editor.id == trimmed) else {
        return Err(LaunchError::UnknownEditor(trimmed.to_string()));
    };
    if !applicable(editor) {
        return Err(LaunchError::WrongPlatform(editor.label));
    }
    let Some(command) = probe(editor.command) else {
        return Err(LaunchError::NotInstalled(editor.label));
    };
    let spawn = Command::new(&command).arg(project_dir).spawn();
    match spawn {
        Ok(_) => Ok(json!({
            "ok": true,
            "editorId": editor.id,
            "path": project_dir.to_string_lossy(),
        })),
        Err(error) => Err(LaunchError::LaunchFailed(format!(
            "Failed to launch {}: {error}",
            editor.label
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 平台名与上游 `currentPlatform()` 的三个取值之一。
    #[test]
    fn platform_is_upstream_shaped() {
        assert!(["win32", "darwin", "linux", "unknown"].contains(&platform()));
    }

    /// 响应形状：`{editors:[{id,label,icon,available}], platform}`。
    #[test]
    fn editors_response_has_upstream_shape() {
        let body = editors_response();
        assert_eq!(body["platform"], platform());
        let editors = body["editors"].as_array().expect("数组");
        assert!(!editors.is_empty());
        for editor in editors {
            assert!(editor["id"].is_string());
            assert!(editor["label"].is_string());
            assert!(editor["icon"].is_string());
            assert!(editor["available"].is_boolean());
        }
    }

    /// 未知编辑器 → 400 `BAD_REQUEST`；空 id → 400。
    #[test]
    fn open_in_rejects_bad_editor_ids() {
        let dir = std::env::temp_dir();
        assert_eq!(
            open_in("no-such-editor", &dir).err().map(|error| error.status()),
            Some(400)
        );
        assert_eq!(open_in("   ", &dir).err().map(|error| error.status()), Some(400));
    }

    /// 不适用于当前平台的条目按 400 拒绝（非 win32 上的 Explorer）。
    #[test]
    fn open_in_rejects_editors_for_other_platforms() {
        if platform() == "win32" {
            return;
        }
        let dir = std::env::temp_dir();
        assert_eq!(open_in("explorer", &dir).err().map(|error| error.status()), Some(400));
    }
}
