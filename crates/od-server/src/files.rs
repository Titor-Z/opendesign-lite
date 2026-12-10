//! 项目文件树：`GET /api/projects/:id/files` 与 `/folders`。
//!
//! 移植上游 `projects.ts` 的 `listFiles` / `listProjectFolders`：
//! * 递归收集，**跳过点开头的文件/目录**与 `.artifact.json` 旁挂文件；
//! * 跳过生成/依赖目录（`node_modules`、`dist`、`target`…，见 `IGNORED_DIRS`）；
//! * 文件按 `mtime` **降序**（最新在前），目录按名字升序；
//! * `since` 参数存在时只返回比它新的文件（增量拉取）。
//!
//! 404 形状按录制：`{"error":{"code":"PROJECT_NOT_FOUND","message":"project not found"}}`
//! ——注意它与 `/api/projects/:id` 的 `message: "not found"` **不同**，也不同于
//! `/conversations` 的字符串形状。三个端点三种写法，都照录制抄。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// 生成/依赖目录：不列、不监听。
pub const IGNORED_DIRS: [&str; 26] = [
    ".git",
    "node_modules",
    "vendor",
    ".od",
    "debug",
    "dist",
    "build",
    ".build",
    "deriveddata",
    "target",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".output",
    "out",
    "coverage",
    ".gradle",
    ".swiftpm",
    ".tmp",
    ".venv",
    "venv",
    "__pycache__",
    ".mypy_cache",
    ".pytest_cache",
    ".tox",
];

/// 上游 `isIgnoredProjectDirName`：大小写无关，且 `deriveddata-*` 前缀也算。
pub fn is_ignored_dir(name: &str) -> bool {
    let normalized = name.to_lowercase();
    IGNORED_DIRS.contains(&normalized.as_str()) || normalized.starts_with("deriveddata-")
}

/// 上游 `kindFor`：把扩展名映射成前端用的类别。
pub fn kind_for(name: &str) -> &'static str {
    if name.ends_with(".sketch.json") {
        return "sketch";
    }
    let extension = Path::new(name)
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "html" | "htm" => "html",
        "svg" => "sketch",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" => {
            if name.starts_with("sketch-") {
                "sketch"
            } else {
                "image"
            }
        }
        "mp4" | "mov" | "webm" => "video",
        "mp3" | "wav" | "m4a" => "audio",
        "css" => "css",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" | "tsx" => "typescript",
        "json" => "json",
        "md" | "mdx" => "markdown",
        _ => "file",
    }
}

/// 上游 `mimeFor` 的最小子集：前端只用它决定预览方式。
pub fn mime_for(name: &str) -> &'static str {
    let extension = Path::new(name)
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "md" | "mdx" => "text/markdown; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

/// 递归收集文件。
fn collect_files(dir: &Path, rel: &str, out: &mut Vec<Value>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let child_rel = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let full = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if is_ignored_dir(&name) {
                continue;
            }
            collect_files(&full, &child_rel, out);
            continue;
        }
        if !kind.is_file() || name.ends_with(".artifact.json") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as f64)
            .unwrap_or(0.0);
        out.push(json!({
            "name": child_rel,
            "path": child_rel,
            "localPath": full.to_string_lossy(),
            "type": "file",
            "size": metadata.len(),
            "mtime": mtime,
            "kind": kind_for(&child_rel),
            "mime": mime_for(&child_rel),
        }));
    }
}

/// 递归收集目录。
fn collect_folders(dir: &Path, rel: &str, out: &mut Vec<Value>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || !entry.path().is_dir() || is_ignored_dir(&name) {
            continue;
        }
        let child_rel = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        out.push(json!({ "name": child_rel, "path": child_rel }));
        collect_folders(&entry.path(), &child_rel, out);
    }
}

/// 列文件：`mtime` 降序；给了 `since` 就只留更新的。
pub fn list_files(root: &Path, since: Option<f64>) -> Vec<Value> {
    let mut out = Vec::new();
    collect_files(root, "", &mut out);
    out.sort_by(|left, right| {
        let key = |value: &Value| value.get("mtime").and_then(Value::as_f64).unwrap_or(0.0);
        key(right)
            .partial_cmp(&key(left))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if let Some(since) = since.filter(|value| *value > 0.0) {
        out.retain(|entry| {
            entry
                .get("mtime")
                .and_then(Value::as_f64)
                .is_some_and(|mtime| mtime > since)
        });
    }
    out
}

/// 列目录：按名字升序。
pub fn list_folders(root: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    collect_folders(root, "", &mut out);
    out.sort_by(|left, right| {
        let key = |value: &Value| {
            value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        key(left).cmp(&key(right))
    });
    out
}

/// 项目根目录（上游 `resolveProjectDir` 的等价实现）。///
/// 规则：
/// * `metadata.baseDir` 是**绝对路径**时，项目就住在那（用户选的项目位置，
///   或被导入的外部文件夹）；
/// * 否则落在**管理目录**：`OD_PROJECTS_DIR` > `$HOME/opendesign`（见 `paths` 模块）。
///
/// 之前这里写死了 `<data>/projects/<id>`，于是「默认项目位置」永远不生效，
/// agent 的工作目录也永远落在应用数据目录里。
pub fn project_dir(data_dir: &Path, project_id: &str, metadata: Option<&Value>) -> PathBuf {
    if let Some(base_dir) = metadata
        .and_then(|value| value.get("baseDir"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        let candidate = PathBuf::from(base_dir);
        // 只有绝对路径才算「外部根」；相对路径是脏数据，不能拿来拼。
        if candidate.is_absolute() {
            return candidate;
        }
    }
    crate::paths::managed_projects_root(data_dir).join(project_id)
}

/// 删除项目时是否允许移除它的目录。
///
/// 三条必须同时满足才删（否则只删数据库行）：
/// 1. 目录是**我们建过的位置**：位于管理根或某个已配置项目位置之下；
/// 2. 目录名就是 projectId（说明是 `locationProjectDir` 建的子目录）；
/// 3. 目录不是管理根/位置根本身（防止配置写错时把整个根删掉）。
///
/// 典型风险场景：用户把 `baseDir` 指向一个真实工作目录（如 `D:/work/my-site`），
/// 那不是我们建的目录，删库时不能连文件一起删。
pub fn removable_project_dir(
    data_dir: &Path,
    project_id: &str,
    metadata: Option<&Value>,
) -> Option<PathBuf> {
    let dir = crate::files::project_dir(data_dir, project_id, metadata);
    let canonical = dir.canonicalize().ok()?;

    // 候选根：管理根（含旧数据目录）与每个已配置位置。
    let mut roots: Vec<PathBuf> = vec![
        crate::paths::managed_projects_root(data_dir),
        crate::migrate_projects::legacy_root(data_dir),
    ];
    for location in crate::app_config::configured_locations(data_dir) {
        roots.push(PathBuf::from(location.path));
    }

    for root in roots {
        let Ok(root) = root.canonicalize() else {
            continue;
        };
        // 必须在根之下（严格子目录，不是根本身）。
        if !canonical.starts_with(&root) || canonical == root {
            continue;
        }
        // 且名字必须正好是 projectId。
        if canonical.file_name().and_then(|name| name.to_str()) == Some(project_id) {
            return Some(canonical);
        }
    }
    None
}

#[cfg(test)]
mod removable_tests {
    use super::*;

    /// 删除边界：管理根下、名字等于 projectId 的子目录可以删。
    #[test]
    fn managed_project_dir_is_removable() {
        let data = std::env::temp_dir().join("od-removable-managed");
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("目录");
        let root = crate::paths::managed_projects_root(&data);
        let dir = root.join("p1");
        std::fs::create_dir_all(&dir).expect("项目目录");
        std::fs::write(dir.join("a.html"), "x").expect("写");
        assert!(removable_project_dir(&data, "p1", None).is_some());
    }

    /// 用户自己的目录（不是我们建的）不能跟着数据库行一起删。
    #[test]
    fn user_folder_outside_roots_is_not_removable() {
        let data = std::env::temp_dir().join("od-removable-user");
        let user_dir = std::env::temp_dir().join("od-removable-user-work");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&user_dir);
        std::fs::create_dir_all(&data).expect("目录");
        std::fs::create_dir_all(&user_dir).expect("用户目录");
        let metadata = serde_json::json!({ "baseDir": user_dir.to_string_lossy() });
        assert!(
            removable_project_dir(&data, "p1", Some(&metadata)).is_none(),
            "不在任何已配置位置之下时不能删"
        );
    }

    /// 即使目录在位置下，名字不等于 projectId 也不删（可能是位置根本身）。
    #[test]
    fn root_itself_is_never_removed() {
        let data = std::env::temp_dir().join("od-removable-root");
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("目录");
        let root = crate::paths::managed_projects_root(&data);
        std::fs::create_dir_all(&root).expect("根");
        let metadata = serde_json::json!({ "baseDir": root.to_string_lossy() });
        assert!(removable_project_dir(&data, "anything", Some(&metadata)).is_none());
    }
}

#[cfg(test)]
mod project_dir_tests {
    use super::*;
    use serde_json::json;

    /// 没有 baseDir：落在管理目录（默认 `$HOME/opendesign`）。
    #[test]
    fn falls_back_to_managed_root() {
        let data = Path::new("D:\\od-data");
        let dir = project_dir(data, "p1", None);
        assert_eq!(dir, crate::paths::managed_projects_root(data).join("p1"));
    }

    /// 绝对 baseDir：直接用（用户选的项目位置 / 导入的外部文件夹）。
    #[test]
    fn honours_absolute_base_dir() {
        // 用平台自己的绝对路径写法：`D:\designs` 在 Linux 上 **不是** 绝对路径
        // （只判 `is_absolute` 会落到管理目录），写死盘符会让这条用例只能在 Windows 上过。
        let (data, base) = if cfg!(windows) {
            ("D:\\od-data", "D:\\designs\\coffee")
        } else {
            ("/tmp/od-data", "/tmp/designs/coffee")
        };
        let metadata = json!({ "baseDir": base });
        assert_eq!(
            project_dir(Path::new(data), "p1", Some(&metadata)),
            PathBuf::from(base)
        );
    }

    /// 相对/空/非字符串的 baseDir 是脏数据，不能拿来拼路径。
    #[test]
    fn ignores_relative_or_empty_base_dir() {
        let data = Path::new("D:\\od-data");
        let managed = crate::paths::managed_projects_root(data).join("p1");
        for metadata in [
            json!({ "baseDir": "relative/dir" }),
            json!({ "baseDir": "   " }),
            json!({ "baseDir": 42 }),
            json!({ "kind": "other" }),
        ] {
            assert_eq!(
                project_dir(data, "p1", Some(&metadata)),
                managed,
                "脏 baseDir 必须回退：{metadata}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("od-files-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).expect("目录");
        std::fs::create_dir_all(dir.join("node_modules")).expect("目录");
        std::fs::write(dir.join("index.html"), "<h1>x</h1>").expect("写");
        std::fs::write(dir.join("sub/app.css"), "body{}").expect("写");
        std::fs::write(dir.join("node_modules/ignored.html"), "x").expect("写");
        std::fs::write(dir.join(".hidden"), "x").expect("写");
        std::fs::write(dir.join("x.artifact.json"), "{}").expect("写");
        dir
    }

    #[test]
    fn lists_files_skipping_dotfiles_artifacts_and_dependency_trees() {
        let names: Vec<String> = list_files(&fixture("list"), None)
            .iter()
            .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
            .collect();
        assert!(names.contains(&"index.html".to_string()));
        assert!(names.contains(&"sub/app.css".to_string()));
        assert!(!names.iter().any(|name| name.contains("node_modules")));
        assert!(!names.iter().any(|name| name.starts_with(".hidden")));
        assert!(!names.iter().any(|name| name.ends_with(".artifact.json")));
    }

    #[test]
    fn files_are_sorted_newest_first() {
        // std 改不了 mtime，所以用「先后写入 + 间隔」制造确定的时间差。
        let dir = fixture("newest");
        std::fs::write(dir.join("older.html"), "x").expect("写");
        std::thread::sleep(std::time::Duration::from_millis(15));
        std::fs::write(dir.join("newer.html"), "y").expect("写");
        let first = &list_files(&dir, None)[0];
        assert_eq!(first["name"].as_str().unwrap_or_default(), "newer.html");
    }
    #[test]
    fn since_filters_out_older_files() {
        let dir = fixture("since");
        let far_future = 4_000_000_000_000.0;
        assert!(list_files(&dir, Some(far_future)).is_empty());
    }

    #[test]
    fn folders_are_listed_without_ignored_trees() {
        let names: Vec<String> = list_folders(&fixture("folders"))
            .iter()
            .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(names, vec!["sub".to_string()]);
    }

    #[test]
    fn kind_and_mime_mapping() {
        assert_eq!(kind_for("a.html"), "html");
        assert_eq!(kind_for("a.sketch.json"), "sketch");
        assert_eq!(kind_for("sketch-1.png"), "sketch");
        assert_eq!(kind_for("a.png"), "image");
        assert_eq!(mime_for("a.css"), "text/css; charset=utf-8");
    }
}
