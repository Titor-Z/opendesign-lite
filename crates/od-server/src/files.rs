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

/// 项目根目录：`<data>/projects/<id>`。
pub fn project_dir(data_dir: &Path, project_id: &str) -> PathBuf {
    data_dir.join("projects").join(project_id)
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
