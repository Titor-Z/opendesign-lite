//! `/api/projects/:id/raw/<path>`：项目文件服务器（预览 iframe 的数据源）。
//!
//! 行为按上游 `routes/project/index.ts:7147` 的实测结果实现（fixture 见
//! `spec/cases/http/raw-*.json`）：
//! * 未知项目 → 404 `PROJECT_NOT_FOUND`；文件不存在 → 404 `FILE_NOT_FOUND`；
//! * `Content-Type` 按扩展名；`Cache-Control: no-cache`；`ETag` + `Last-Modified`；
//! * **只有 `If-None-Match` 会触发 304**（实测 `If-Modified-Since` 仍回 200）；
//! * **不支持 Range**（实测 `Range: bytes=0-9` 仍回整块 200）；
//! * `Origin: null`（srcdoc / 沙箱 iframe）→ `Access-Control-Allow-Origin: *`；
//! * Vite 目录特例：HTML 里出现 `<script type="module" src="/src/…">` 时改送
//!   同目录 `dist/index.html`，并把 `href|src="/assets/…"` 重写成 `dist/assets/…`。

use std::path::{Path, PathBuf};

use serde_json::Value;

/// 计算 ETag：`W/"<size hex>-<mtime ms hex>"`（弱校验，与上游同语义）。
///
/// 上游实测值是另一套 16 位十六进制串，但两者都由 size+mtime 派生：
/// 只要**文件变了 ETag 必变**，缓存语义就一致。
pub fn etag_for(size: u64, mtime_ms: u64) -> String {
    format!("W/\"{size:x}-{mtime_ms:x}\"")
}

/// 从 `metadata` 取 size 与 mtime（毫秒）。
pub fn stat_info(metadata: &std::fs::Metadata) -> (u64, u64) {
    let mtime = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    (metadata.len(), mtime)
}

/// `If-None-Match` 是否命中（支持逗号分隔的多值与 `*`）。
pub fn if_none_match_hits(header: Option<&str>, etag: &str) -> bool {
    let Some(raw) = header else {
        return false;
    };
    raw.split(',').any(|tag| {
        let tag = tag.trim();
        tag == "*" || tag == etag
    })
}

/// 是否 Vite dev 入口（正则与上游一致）。
pub fn is_vite_dev_html_entry(html: &str) -> bool {
    // 上游：<script … type="module" … src="/src/…">…</script>
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0;
    while let Some(index) = lower[cursor..].find("<script") {
        let start = cursor + index;
        let Some(end_rel) = lower[start..].find("</script>") else {
            break;
        };
        let tag = &lower[start..start + end_rel];
        if tag.contains("type=\"module\"")
            && tag.contains("src=\"/src/")
            && !tag.contains("type=\"modulex\"")
        {
            return true;
        }
        cursor = start + end_rel + 9;
    }
    false
}

/// 把 dist HTML 里的 `/assets/` 引用改写成 `dist/assets/`（上游同款重写）。
pub fn rewrite_vite_dist_asset_urls(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 16);
    let mut rest = html;
    loop {
        match rest.find("/assets/") {
            None => {
                out.push_str(rest);
                break;
            }
            Some(index) => {
                // 只有紧跟在 href=" / src=' 之后的才改（与上游正则一致）。
                let prefix = &rest[..index];
                let is_asset_ref = prefix.ends_with("href=\"")
                    || prefix.ends_with("href='")
                    || prefix.ends_with("src=\"")
                    || prefix.ends_with("src='")
                    || prefix.ends_with("href=\"")
                    || prefix.ends_with("src =\"");
                out.push_str(prefix);
                if is_asset_ref {
                    out.push_str("dist/assets/");
                } else {
                    out.push_str("/assets/");
                }
                rest = &rest[index + "/assets/".len()..];
            }
        }
    }
    out
}

/// 解析请求里的相对路径：拒绝穿越与绝对路径，返回可拼接的规范相对路径。
///
/// 与上游不同的一点：上游把非法路径交给路由/文件解析去 404；这里显式拒绝，
/// 语义仍是 404（不泄露真实路径）。
pub fn safe_relative_path(raw: &str) -> Option<PathBuf> {
    let decoded = percent_decode(raw)?;
    let decoded = decoded.replace('\\', "/");
    if decoded.is_empty() || decoded.starts_with('/') {
        return None;
    }
    // 盘符（C:）或 UNC 前缀都算绝对路径。
    if decoded.len() >= 2 && decoded.as_bytes()[1] == b':' {
        return None;
    }
    let mut path = PathBuf::new();
    for segment in decoded.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return None;
        }
        if segment.contains('\0') {
            return None;
        }
        path.push(segment);
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

/// 百分号解码（`%2e` 也要能识别成 `.`，否则穿越检查会被绕过）。
fn percent_decode(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = raw.get(index + 1..index + 3)?;
            let value = u8::from_str_radix(hex, 16).ok()?;
            out.push(value);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// 文件不存在时的 404 形状（上游 `FILE_NOT_FOUND`，message 里带原始 stat 错误）。
pub fn file_not_found_body(path: &Path) -> Value {
    serde_json::json!({
        "error": {
            "code": "FILE_NOT_FOUND",
            "message": format!(
                "Error: ENOENT: no such file or directory, stat '{}'",
                path.display()
            ),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etag_changes_with_size_and_mtime() {
        assert_ne!(etag_for(10, 100), etag_for(11, 100));
        assert_ne!(etag_for(10, 100), etag_for(10, 101));
        assert_eq!(etag_for(10, 100), etag_for(10, 100));
        assert!(etag_for(10, 100).starts_with("W/\""));
    }

    #[test]
    fn if_none_match_matches_either_value() {
        let etag = etag_for(96, 1000);
        assert!(if_none_match_hits(Some(&etag), &etag));
        assert!(if_none_match_hits(Some("\"other\", *"), &etag));
        assert!(!if_none_match_hits(Some("\"other\""), &etag));
        assert!(!if_none_match_hits(None, &etag));
    }

    #[test]
    fn vite_entry_is_detected_like_upstream() {
        let dev =
            r#"<html><head><script type="module" src="/src/main.tsx"></script></head></html>"#;
        assert!(is_vite_dev_html_entry(dev));
        let normal = r#"<html><head><script src="./app.js"></script></head></html>"#;
        assert!(!is_vite_dev_html_entry(normal));
        // dist 版本（已迁移）不应再被认为是 dev 入口。
        let dist = r#"<html><head><script type="module" crossorigin src="dist/assets/app.js"></script></head></html>"#;
        assert!(!is_vite_dev_html_entry(dist));
    }

    #[test]
    fn dist_asset_urls_are_rewritten_only_in_attributes() {
        let html = r#"<link rel="stylesheet" href="/assets/app.css"><script src='/assets/app.js'></script><p>/assets/ untouched</p>"#;
        let out = rewrite_vite_dist_asset_urls(html);
        assert!(out.contains(r#"href="dist/assets/app.css""#));
        assert!(out.contains(r#"src='dist/assets/app.js'"#));
        assert!(out.contains("/assets/ untouched"));
    }

    #[test]
    fn traversal_and_absolute_paths_are_rejected() {
        assert!(safe_relative_path("index.html").is_some());
        assert!(safe_relative_path("multi/style.css").is_some());
        assert!(safe_relative_path("../etc/passwd").is_none());
        assert!(safe_relative_path("%2e%2e/etc/passwd").is_none());
        assert!(safe_relative_path("%2E%2E%2Fetc").is_none());
        assert!(safe_relative_path("/etc/passwd").is_none());
        assert!(safe_relative_path("C:\\Windows\\win.ini").is_none());
        assert!(safe_relative_path("a\\..\\b").is_none());
        assert!(safe_relative_path("").is_none());
    }

    #[test]
    fn file_not_found_body_shape_matches_upstream() {
        let body = file_not_found_body(Path::new("D:/x/y.html"));
        assert_eq!(body["error"]["code"], "FILE_NOT_FOUND");
        assert!(
            body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("ENOENT")
        );
    }
}
