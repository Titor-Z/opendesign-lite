//! 壳的静态资源层：把前端构建产物映射成 WebView 能直接吃的响应。
//!
//! Tauri 的窗口与 WebView 是平台相关的 I/O，这里只搬**能在 CI 里证明对**的
//! 那部分：URL → 文件、路径穿越防护、MIME 判定、SPA 回退。
//!
//! 为什么单独搬这层：Electron/Next 时代前端由 Node 进程按需渲染，换成静态
//! 产物后「哪个 URL 该给哪个文件、什么类型、找不到时给什么」就成了新的行为
//! 面。它必须自己立得住，否则窗口起来了也是白屏。

use std::path::{Component, Path, PathBuf};

/// 一次静态请求的解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticResolution {
    /// 命中某个文件。
    File {
        /// 相对站点根的路径（已去掉前导 `/`）。
        relative: PathBuf,
        /// MIME 类型。
        mime: &'static str,
    },
    /// 路径不合法（穿越、绝对路径、包含非法组件）。
    Forbidden,
    /// 没有命中，且不该回退（带扩展名的请求）。
    NotFound,
    /// 没有命中，回退到 `index.html`（前端路由）。
    Fallback {
        /// 回退目标，恒为 `index.html`。
        relative: PathBuf,
        /// MIME 类型。
        mime: &'static str,
    },
}

/// 单个文件大小上限，防止把巨物塞进 WebView。
pub const MAX_ASSET_BYTES: u64 = 64 * 1024 * 1024;

/// 常见前端产物的 MIME 表。查不到的扩展名按 `application/octet-stream`。
const MIME_TABLE: [(&str, &str); 20] = [
    ("html", "text/html; charset=utf-8"),
    ("htm", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("json", "application/json; charset=utf-8"),
    ("map", "application/json; charset=utf-8"),
    ("wasm", "application/wasm"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
    ("txt", "text/plain; charset=utf-8"),
    ("xml", "application/xml"),
];

/// 按扩展名判 MIME。
pub fn mime_for(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase());
    match extension {
        Some(name) => MIME_TABLE
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, mime)| *mime)
            .unwrap_or("application/octet-stream"),
        None => "application/octet-stream",
    }
}

/// 判断一个请求路径是否带扩展名（决定要不要回退到 `index.html`）。
fn has_extension(relative: &Path) -> bool {
    relative.extension().is_some()
}

/// 把 URL 路径规范化成安全的相对路径。
///
/// 拒绝：绝对路径、任何 `..`、盘符或前缀组件、空段之外的怪东西。
fn sanitize(url_path: &str) -> Option<PathBuf> {
    // 去掉 query 与 fragment。
    let without_query = url_path
        .split_once('?')
        .map(|(head, _)| head)
        .unwrap_or(url_path);
    let without_fragment = without_query
        .split_once('#')
        .map(|(head, _)| head)
        .unwrap_or(without_query);
    // 逐段解码 `%2e` 之类，避免用编码绕过 `..` 检查。
    let decoded = percent_decode(without_fragment)?;
    let mut relative = PathBuf::new();
    for segment in decoded.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return None;
        }
        let candidate = Path::new(segment);
        // 只接受普通文件名组件：`C:`、UNC 前缀之类一律拒绝。
        match candidate.components().next() {
            Some(Component::Normal(_)) if candidate.components().count() == 1 => {}
            _ => return None,
        }
        relative.push(segment);
    }
    Some(relative)
}

/// 最小百分号解码：只处理 `${...}` 里的两位十六进制，其余原样保留。
/// 解出 `/` 或 `\` 时返回 `None` —— 那会改变分段语义。
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                // 解码出的 `/` 会改变分段语义，直接判非法。
                if value == b'/' || value == b'\\' {
                    return None;
                }
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned().into()
}

/// 解析一次静态请求。
///
/// * `url_path`：请求的路径部分（可以带 query）。
/// * `exists`：给定相对路径，判断站点根下是否真有这个文件。
pub fn resolve(url_path: &str, exists: &dyn Fn(&Path) -> bool) -> StaticResolution {
    let Some(relative) = sanitize(url_path) else {
        return StaticResolution::Forbidden;
    };
    if relative.as_os_str().is_empty() {
        return StaticResolution::Fallback {
            relative: PathBuf::from("index.html"),
            mime: mime_for(Path::new("index.html")),
        };
    }
    if exists(&relative) {
        return StaticResolution::File {
            mime: mime_for(&relative),
            relative,
        };
    }
    // 目录请求等价于该目录下的 index.html。
    let directory_index = relative.join("index.html");
    if exists(&directory_index) {
        return StaticResolution::File {
            mime: mime_for(&directory_index),
            relative: directory_index,
        };
    }
    if has_extension(&relative) {
        return StaticResolution::NotFound;
    }
    StaticResolution::Fallback {
        relative: PathBuf::from("index.html"),
        mime: mime_for(Path::new("index.html")),
    }
}

/// 把相对路径拼到站点根下，并再次确认没跑出根目录。
pub fn join_under_root(root: &Path, relative: &Path) -> Option<PathBuf> {
    // Windows 上 `/etc/passwd` 不是「绝对」但是「有根」，两者都要拒。
    if relative.is_absolute() || relative.has_root() {
        return None;
    }
    if relative
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return None;
    }
    Some(root.join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(files: &'static [&'static str]) -> impl Fn(&Path) -> bool {
        move |path: &Path| files.iter().any(|known| Path::new(known) == path)
    }

    #[test]
    fn hashed_assets_get_correct_mime() {
        let exists = only(&["assets/index-a1b2c3.js", "assets/app.css", "index.html"]);
        match resolve("/assets/index-a1b2c3.js", &exists) {
            StaticResolution::File { relative, mime } => {
                assert_eq!(relative, PathBuf::from("assets/index-a1b2c3.js"));
                assert_eq!(mime, "text/javascript; charset=utf-8");
            }
            other => panic!("应当命中文件，实际 {other:?}"),
        }
    }

    #[test]
    fn unknown_url_falls_back_to_index() {
        let exists = only(&["index.html"]);
        match resolve("/projects/42", &exists) {
            StaticResolution::Fallback { relative, mime } => {
                assert_eq!(relative, PathBuf::from("index.html"));
                assert_eq!(mime, "text/html; charset=utf-8");
            }
            other => panic!("应当回退，实际 {other:?}"),
        }
        assert_eq!(
            resolve("/", &exists),
            StaticResolution::Fallback {
                relative: PathBuf::from("index.html"),
                mime: "text/html; charset=utf-8",
            }
        );
    }

    #[test]
    fn missing_asset_is_404_not_fallback() {
        let exists = only(&["index.html"]);
        assert_eq!(
            resolve("/assets/missing.js", &exists),
            StaticResolution::NotFound
        );
    }

    #[test]
    fn traversal_is_forbidden() {
        let exists = only(&["index.html"]);
        for path in [
            "/../etc/passwd",
            "/assets/../../secret",
            "/%2e%2e/secret",
            "/%2fetc",
            "/C:/Windows/win.ini",
            "/foo/..",
        ] {
            assert_eq!(
                resolve(path, &exists),
                StaticResolution::Forbidden,
                "路径 {path} 应当被拒"
            );
        }
    }

    #[test]
    fn query_and_fragment_are_ignored() {
        let exists = only(&["assets/app.js"]);
        assert_eq!(
            resolve("/assets/app.js?v=2#x", &exists),
            StaticResolution::File {
                relative: PathBuf::from("assets/app.js"),
                mime: "text/javascript; charset=utf-8",
            }
        );
    }

    #[test]
    fn directory_requests_use_index_html() {
        let exists = only(&["docs/index.html"]);
        assert_eq!(
            resolve("/docs", &exists),
            StaticResolution::File {
                relative: PathBuf::from("docs/index.html"),
                mime: "text/html; charset=utf-8",
            }
        );
    }

    #[test]
    fn join_under_root_refuses_escape() {
        let root = Path::new("/srv/site");
        assert_eq!(
            join_under_root(root, Path::new("assets/app.js")),
            Some(PathBuf::from("/srv/site/assets/app.js"))
        );
        assert_eq!(join_under_root(root, Path::new("../x")), None);
        assert_eq!(join_under_root(root, Path::new("/etc/passwd")), None);
    }
}
