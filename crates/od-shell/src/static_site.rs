//! 壳的静态资源层：把前端构建产物映射成 WebView 能直接吃的响应。
//!
//! Tauri 的窗口与 WebView 是平台相关的 I/O，这里只搬**能在 CI 里证明对**的
//! 那部分：URL → 文件、路径穿越防护、MIME 判定、SPA 回退。
//!
//! 回退规则不是自创的，逐条对齐上游 `apps/daemon/src/static-spa.ts`：
//! 只有 `GET/HEAD`、排除 `/api`、`/artifacts`、`/frames`、`/_next` 四个前缀、
//! 且 `Accept` 为空 / 含 `text/html` / 含 `*/*` 时，才回 `index.html`。
//! 注意含 `*/*`：浏览器的模块请求就是 `*/*`，所以**缺失的 chunk 也会拿到
//! index.html**（上游实测如此，见 `spec/cases/http/spa-missing-asset-script.toml`）。
//! 这与「缺资源必须 404」的直觉相反，真值仍以录制为准。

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
    /// 没有命中且不回退。
    NotFound,
    /// 没有命中，回退到 `index.html`（前端路由，或缺失资源被 SPA 兜住）。
    Fallback {
        /// 回退目标，恒为 `index.html`。
        relative: PathBuf,
        /// MIME 类型。
        mime: &'static str,
    },
}

/// 一次静态请求的判定输入（与上游 `StaticSpaFallbackRequestLike` 同形）。
#[derive(Debug, Clone, Copy)]
pub struct StaticRequest<'a> {
    /// HTTP 方法。
    pub method: &'a str,
    /// 请求路径（可带 query）。
    pub path: &'a str,
    /// `Accept` 头；缺省为 `None`。
    pub accept: Option<&'a str>,
}

/// 上游排除的前缀：这些路径即使没命中文件也不回 `index.html`。
const SPA_FALLBACK_EXCLUDED_PREFIXES: [&str; 4] = ["/api", "/artifacts", "/frames", "/_next"];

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

/// 判定这次请求是否该回退到 `index.html`（逐条照抄上游 `isStaticSpaFallbackRequest`）。
pub fn is_spa_fallback_request(method: &str, path: &str, accept: Option<&str>) -> bool {
    if method != "GET" && method != "HEAD" {
        return false;
    }
    // 去掉 query/fragment 后再比前缀，避免 `?x=/api` 之类的伪造。
    let bare = path.split(['?', '#']).next().unwrap_or(path);
    if SPA_FALLBACK_EXCLUDED_PREFIXES.iter().any(|prefix| {
        bare == *prefix
            || bare.starts_with(&format!("{prefix}/"))
    }) {
        return false;
    }
    let accept = accept.unwrap_or("");
    accept.is_empty() || accept.contains("text/html") || accept.contains("*/*")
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
        // 盘符（`C:`）与反斜杠必须显式拒：`Path::components()` 的行为跟着平台变——
        // `C:` 在 Windows 上是 Prefix，在 Linux 上只是普通文件名，于是同一条请求
        // 在 Windows 判 Forbidden、在 Linux 会被拼进站点根。跨平台逻辑不能依赖这个差异。
        if segment.contains(':') || segment.contains('\\') {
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
/// * `request`：方法、路径、`Accept`。
/// * `exists`：给定相对路径，判断站点根下是否真有这个文件。
pub fn resolve(request: StaticRequest<'_>, exists: &dyn Fn(&Path) -> bool) -> StaticResolution {
    let Some(relative) = sanitize(request.path) else {
        return StaticResolution::Forbidden;
    };
    let fallback = || StaticResolution::Fallback {
        relative: PathBuf::from("index.html"),
        mime: mime_for(Path::new("index.html")),
    };
    if relative.as_os_str().is_empty() {
        return fallback();
    }
    if exists(&relative) {
        return StaticResolution::File {
            mime: mime_for(&relative),
            relative,
        };
    }
    // 目录请求等价于该目录下的 index.html（express.static 的行为）。
    let directory_index = relative.join("index.html");
    if exists(&directory_index) {
        return StaticResolution::File {
            mime: mime_for(&directory_index),
            relative: directory_index,
        };
    }
    if is_spa_fallback_request(request.method, request.path, request.accept) {
        return fallback();
    }
    StaticResolution::NotFound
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

    /// 带 `Accept: text/html` 的 GET 是最常见的浏览器导航。
    fn get_html<'a>(path: &'a str) -> StaticRequest<'a> {
        StaticRequest {
            method: "GET",
            path,
            accept: Some("text/html,application/xhtml+xml"),
        }
    }

    #[test]
    fn hashed_assets_get_correct_mime() {
        let exists = only(&["assets/index-a1b2c3.js", "assets/app.css", "index.html"]);
        match resolve(get_html("/assets/index-a1b2c3.js"), &exists) {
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
        for path in ["/projects/42", "/projects/42/files/index.html", "/"] {
            match resolve(get_html(path), &exists) {
                StaticResolution::Fallback { relative, mime } => {
                    assert_eq!(relative, PathBuf::from("index.html"), "路径 {path}");
                    assert_eq!(mime, "text/html; charset=utf-8");
                }
                other => panic!("路径 {path} 应当回退，实际 {other:?}"),
            }
        }
    }

    /// 上游实测：模块请求带 `Accept: */*`，缺失的 chunk 也拿到 index.html。
    #[test]
    fn missing_asset_with_any_accept_falls_back_like_upstream() {
        let exists = only(&["index.html"]);
        let script = StaticRequest {
            method: "GET",
            path: "/assets/missing.js",
            accept: Some("*/*"),
        };
        assert!(matches!(
            resolve(script, &exists),
            StaticResolution::Fallback { .. }
        ));
        assert!(matches!(
            resolve(get_html("/assets/missing.js"), &exists),
            StaticResolution::Fallback { .. }
        ));
    }

    /// 没有 `Accept` 也算「随便什么都行」，与上游一致。
    #[test]
    fn missing_request_without_accept_falls_back() {
        let exists = only(&["index.html"]);
        let bare = StaticRequest {
            method: "GET",
            path: "/projects/42",
            accept: None,
        };
        assert!(matches!(
            resolve(bare, &exists),
            StaticResolution::Fallback { .. }
        ));
    }

    /// `Accept` 明确不要 HTML（例如 JSON 客户端）时不回退。
    #[test]
    fn non_html_accept_does_not_fall_back() {
        let exists = only(&["index.html"]);
        let json = StaticRequest {
            method: "GET",
            path: "/projects/42",
            accept: Some("application/json"),
        };
        assert_eq!(resolve(json, &exists), StaticResolution::NotFound);
    }

    /// 四个排除前缀不回退，方法只认 GET/HEAD。
    #[test]
    fn excluded_prefixes_and_methods_do_not_fall_back() {
        let exists = only(&["index.html"]);
        for path in ["/api", "/api/nope", "/artifacts/x", "/frames/y", "/_next/z"] {
            assert_eq!(
                resolve(get_html(path), &exists),
                StaticResolution::NotFound,
                "路径 {path} 不该回退"
            );
        }
        let post = StaticRequest {
            method: "POST",
            path: "/projects/42",
            accept: Some("text/html"),
        };
        assert_eq!(resolve(post, &exists), StaticResolution::NotFound);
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
                resolve(get_html(path), &exists),
                StaticResolution::Forbidden,
                "路径 {path} 应当被拒"
            );
        }
    }

    #[test]
    fn query_and_fragment_are_ignored() {
        let exists = only(&["assets/app.js"]);
        assert_eq!(
            resolve(get_html("/assets/app.js?v=2#x"), &exists),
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
            resolve(get_html("/docs"), &exists),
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
