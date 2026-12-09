//! 发给 agent 的「工作目录」提示。
//!
//! 逐字移植上游 `runtimes/chat-prompt-inputs.ts` 的 `formatDesignFilesWorkspaceHint`。
//! 这段文本告诉 agent：**你的工作目录是哪里**、现有文件/目录有哪些、新交付物该怎么起名。
//!
//! 为什么必须逐字节：它直接进入发给模型的正文。少了它，agent 不知道往哪写文件，
//! 只能回「项目目录为空」并自行编造前提（例如「无媒体服务凭证，只好画 SVG」）——
//! 这正是本轮要修的问题。真值由 `parity/cwd-hint-harness.mjs` 从上游源码切片执行生成，
//! 落在 `parity/cwd-hint-cases.json`，测试逐字节比对。

/// 目录列表上限（上游 `DESIGN_FILES_HINT_FOLDER_LIMIT`）。
const FOLDER_LIMIT: usize = 40;
/// 文件列表上限（上游 `DESIGN_FILES_HINT_FILE_LIMIT`）。
const FILE_LIMIT: usize = 80;

/// 一个文件或目录条目（对应上游 `DesignFilesHintEntry`）。
#[derive(Debug, Clone, Default)]
pub struct Entry {
    /// 展示名。
    pub name: String,
    /// 相对路径；为空时用 `name`。
    pub path: Option<String>,
    /// 种类（`html` / `css` / `folder` …）。
    pub kind: Option<String>,
    /// 字节数；目录忽略。
    pub size: Option<f64>,
}

/// 上游 `formatProjectEntrySize`：0/负数不显示；B / KB / MB 三档。
fn format_entry_size(size: f64) -> String {
    if !size.is_finite() || size <= 0.0 {
        return String::new();
    }
    if size < 1024.0 {
        return format!("{} B", size.round() as i64);
    }
    if size < 1024.0 * 1024.0 {
        return format!("{} KB", (size / 1024.0).round() as i64);
    }
    format!("{:.1} MB", size / (1024.0 * 1024.0))
}

/// 上游 `formatDesignFilesEntryLine`：`- \`path\` (kind, size)`。
fn format_entry_line(entry: &Entry, fallback_kind: Option<&str>) -> Option<String> {
    let path = if entry.path.as_deref().is_some_and(|text| !text.is_empty()) {
        entry.path.clone().unwrap_or_default()
    } else if !entry.name.is_empty() {
        entry.name.clone()
    } else {
        return None;
    };
    let kind = fallback_kind
        .or(entry.kind.as_deref())
        .unwrap_or("file")
        .to_string();
    let size = if kind == "folder" {
        String::new()
    } else {
        format_entry_size(entry.size.unwrap_or(0.0))
    };
    let detail = if size.is_empty() {
        kind
    } else {
        format!("{kind}, {size}")
    };
    Some(format!("- `{path}` ({detail})"))
}

/// 上游 `formatDesignFilesWorkspaceHint` 的逐字节等价实现。
///
/// `cwd` 为空白时返回空串（上游同样如此：没有工作目录就没有这段提示）。
pub fn design_files_workspace_hint(cwd: &str, files: &[Entry], folders: &[Entry]) -> String {
    if cwd.trim().is_empty() {
        return String::new();
    }
    let folder_lines: Vec<String> = folders
        .iter()
        .take(FOLDER_LIMIT)
        .filter_map(|folder| format_entry_line(folder, Some("folder")))
        .collect();
    let file_lines: Vec<String> = files
        .iter()
        .take(FILE_LIMIT)
        .filter_map(|file| {
            let kind = file.kind.clone();
            format_entry_line(file, Some(kind.as_deref().unwrap_or("file")))
        })
        .collect();
    let total_folders = folders.len();
    let total_files = files.len();
    let omitted_folders = total_folders.saturating_sub(folder_lines.len());
    let omitted_files = total_files.saturating_sub(file_lines.len());

    let mut lines: Vec<String> = vec![
        String::new(),
        String::new(),
        "## Design Files workspace".to_string(),
        format!(
            "The Design Files panel is backed by your current working directory: `{cwd}`. Write project files relative to this directory (for example `investor-pitch-deck.html`, `refund-dashboard.html`, or `assets/x.png`). The user can browse these files in real time."
        ),
        "For new user-facing deliverables, choose semantic filenames from the brief instead of defaulting to `index.html`. Preserve existing filenames when the task is an edit.".to_string(),
        "The selected/attached files for a turn are only a shortcut for priority and ordering. If the user did not attach any file, do not assume there are no relevant Design Files.".to_string(),
        "When the request refers to existing files, asks you to choose a file, says \"current\", \"this design\", \"the deck\", \"the image\", \"the folder\", or depends on project state, inspect/search/read this workspace before answering or editing. Prefer project-relative paths, use the active workspace context as the default target, and ask only if multiple plausible targets remain after inspection.".to_string(),
        "For non-trivial inspection or edits, surface progress through visible planning/status/tool events instead of silently guessing.".to_string(),
        String::new(),
        format!(
            "Current Design Files snapshot: {total_folders} folder{}, {total_files} file{}.",
            plural(total_folders),
            plural(total_files)
        ),
    ];

    if !folder_lines.is_empty() {
        lines.push(String::new());
        lines.push("Folders:".to_string());
        lines.extend(folder_lines.clone());
        if omitted_folders > 0 {
            lines.push(format!(
                "- ... {omitted_folders} more folder{} omitted",
                plural(omitted_folders)
            ));
        }
    }

    if !file_lines.is_empty() {
        lines.push(String::new());
        lines.push("Files:".to_string());
        lines.extend(file_lines.clone());
        if omitted_files > 0 {
            lines.push(format!(
                "- ... {omitted_files} more file{} omitted",
                plural(omitted_files)
            ));
        }
    }

    if folder_lines.is_empty() && file_lines.is_empty() {
        lines.push(String::new());
        lines.push(
            "No user-visible Design Files exist yet. Create clear project-relative files when the task requires output."
                .to_string(),
        );
    }

    lines.join("\n")
}

/// 复数后缀：上游写成 `=== 1 ? '' : 's'`。
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_entry(value: &serde_json::Value) -> Entry {
        Entry {
            name: value
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string(),
            path: value
                .get("path")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            kind: value
                .get("kind")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            size: value.get("size").and_then(serde_json::Value::as_f64),
        }
    }

    /// 与上游生成的 golden 逐字节比对（`parity/cwd-hint-cases.json`）。
    #[test]
    fn matches_upstream_golden_byte_for_byte() {
        let raw = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../parity/cwd-hint-cases.json"
        ))
        .expect("读 golden");
        let cases: serde_json::Value = serde_json::from_str(&raw).expect("解析 golden");
        let cases = cases.as_array().expect("数组");
        assert!(!cases.is_empty());
        for case in cases {
            let name = case["name"].as_str().unwrap_or("(未命名)");
            let cwd = case["cwd"].as_str().unwrap_or_default();
            let files: Vec<Entry> = case["files"]
                .as_array()
                .map(|items| items.iter().map(json_entry).collect())
                .unwrap_or_default();
            let folders: Vec<Entry> = case["folders"]
                .as_array()
                .map(|items| items.iter().map(json_entry).collect())
                .unwrap_or_default();
            let expected = case["hint"].as_str().unwrap_or_default();
            assert_eq!(
                design_files_workspace_hint(cwd, &files, &folders),
                expected,
                "case `{name}` 与上游不逐字节一致"
            );
        }
    }

    #[test]
    fn blank_cwd_produces_no_hint() {
        assert_eq!(design_files_workspace_hint("   ", &[], &[]), "");
    }

    #[test]
    fn size_formatting_matches_js_rounding() {
        assert_eq!(format_entry_size(0.0), "");
        assert_eq!(format_entry_size(-5.0), "");
        assert_eq!(format_entry_size(1023.0), "1023 B");
        assert_eq!(format_entry_size(1536.0), "2 KB");
        assert_eq!(format_entry_size(1.5 * 1024.0 * 1024.0), "1.5 MB");
    }
}
