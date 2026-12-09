//! 插件域的 HTTP 读面（对齐 `apps/daemon/src/routes/plugins/{index,assets,marketplaces}.ts`）。
//!
//! 本轮实现：
//!
//! | 路由 | 行为 |
//! | --- | --- |
//! | `GET /api/plugins` | 列表（含 baked preview、workspace 可见性、strategy 排除） |
//! | `GET /api/plugins/:id` | 单条；不存在 → 404 `{error:'plugin not found'}` |
//! | `GET /api/plugins/:id/asset/*path` | 沙箱化静态资产（CSP + nosniff + 越界拒绝） |
//! | `GET /api/plugins/:id/preview` | 候选 HTML 里挑第一个能读的，注入 `<base>` 并改写相对 URL |
//! | `GET /api/plugins/:id/example/:name` | 同上，候选来自 `od.useCase.exampleOutputs` |
//! | `GET /api/marketplaces` `/:id` `/:id/plugins` | 市场读面 |

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::marketplaces::{self, Marketplace};
use super::record::InstalledPlugin;
use super::{BUNDLED_PLUGINS_DIR, preview_bakes};
use crate::http::AppState;

/// 插件预览/资产统一的 CSP（与上游一字不差）。
const PLUGIN_CSP: &str = "default-src 'none'; img-src 'self' data: blob:; media-src 'self' data: blob:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'none'; frame-ancestors 'self'";

/// 单个预览/资产的大小上限（5 MiB）。
const ASSET_LIMIT_BYTES: u64 = 5 * 1024 * 1024;

/// 404 文本：`{error:'plugin not found'}`。
fn plugin_not_found() -> Response {
    (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "plugin not found" }))).into_response()
}

/// 从库里取一条插件；同时把随包根规范化成绝对路径（用于 `fsPath` 比较）。
fn load_plugin(state: &AppState, id: &str) -> Option<InstalledPlugin> {
    let connection = state.db.lock().ok()?;
    super::record::get_installed_plugin(&connection, id).ok().flatten()
}

/// 目录类响应的缓存语义：每次都回源校验（ETag），但允许浏览器缓存副本。
/// 配合 `add_etag` 的 304 分支，重复进页面不再重传几 MB 的 JSON。
fn cacheable(mut response: Response) -> Response {
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=0, must-revalidate"),
    );
    response
}

/// `GET /api/plugins`
pub async fn plugins_list(State(state): State<Arc<AppState>>) -> Response {
    let records = {
        let Ok(connection) = state.db.lock() else {
            return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
        };
        match super::record::list_installed_plugins(&connection, Some("")) {
            Ok(records) => records,
            Err(error) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(json!({ "error": error.to_string() })),
                )
                    .into_response();
            }
        }
    };
    let mut values: Vec<Value> = records
        .iter()
        .map(|record| serde_json::to_value(record).unwrap_or(Value::Null))
        .collect();
    preview_bakes::apply_baked_previews(
        &mut values,
        previews_dir().parent().unwrap_or(Path::new(".")),
    );
    cacheable(axum::Json(json!({ "plugins": values })).into_response())
}/// `GET /api/plugins/:id`
pub async fn plugin_detail(State(state): State<Arc<AppState>>, AxumPath(id): AxumPath<String>) -> Response {
    match load_plugin(&state, &id) {
        Some(record) => {
            let mut value = serde_json::to_value(&record).unwrap_or(Value::Null);
            let mut list = vec![value.clone()];
            preview_bakes::apply_baked_previews(
                &mut list,
                previews_dir().parent().unwrap_or(Path::new(".")),
            );
            value = list.remove(0);
            cacheable(axum::Json(value).into_response())
        }
        None => plugin_not_found(),
    }
}

/// 扩展名 → Content-Type（与上游 `assets.ts` 同一张表）。
fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "md" | "markdown" => "text/markdown; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// 路径是否留在根目录内（拒绝 `..`、绝对路径、NUL）。
fn stays_inside(root: &Path, candidate: &Path) -> bool {
    candidate == root || candidate.starts_with(root)
}

/// `GET /api/plugins/:id/asset/*path`
pub async fn plugin_asset(
    State(state): State<Arc<AppState>>,
    AxumPath((id, path)): AxumPath<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let Some(record) = load_plugin(&state, &id) else {
        return plugin_not_found();
    };
    if path.is_empty() || path.contains("..") || path.starts_with('/') || path.contains('\0') {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "invalid asset path" }))).into_response();
    }
    let root = PathBuf::from(&record.fs_path);
    let resolved = root.join(&path);
    if !stays_inside(&root, &resolved) {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "asset escape rejected" }))).into_response();
    }
    // 只对「随包插件声明的 assets」放行 `Origin: null`（沙箱 iframe 的 WebGL/字体需要）。
    let declared = record
        .manifest
        .get("od")
        .and_then(|od| od.get("context"))
        .and_then(|context| context.get("assets"))
        .and_then(Value::as_array)
        .map(|assets| {
            assets.iter().filter_map(Value::as_str).any(|asset| {
                let candidate = root.join(asset);
                candidate == resolved
            })
        })
        .unwrap_or(false);
    let public_bundled_asset = record.source_kind == "bundled" && declared;
    let origin_is_null = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        == Some("null");
    if origin_is_null && !public_bundled_asset {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(json!({ "error": "Origin: null requires a declared bundled asset" })),
        )
            .into_response();
    }
    let Ok(metadata) = std::fs::metadata(&resolved) else {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "asset not found" }))).into_response();
    };
    if !metadata.is_file() {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "asset not found" }))).into_response();
    }
    if metadata.len() > ASSET_LIMIT_BYTES && metadata.len() > 0 {
        // 与上游一致：媒体文件走流式（我们不实现 Range，直接放行大小上限）。
        if !is_media(&resolved) {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                axum::Json(json!({ "error": "preview asset too large" })),
            )
                .into_response();
        }
    }
    let Ok(bytes) = std::fs::read(&resolved) else {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "asset not found" }))).into_response();
    };
    let mut response = Response::new(Body::from(bytes));
    let out = response.headers_mut();
    out.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(PLUGIN_CSP));
    out.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type_for(&resolved)),
    );
    if public_bundled_asset {
        out.append(header::VARY, HeaderValue::from_static("Origin"));
        if origin_is_null {
            out.insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("null"),
            );
        }
    }
    response
}

/// 媒体扩展名（上游走 `sendFile`，允许超出 5 MiB）。
fn is_media(path: &Path) -> bool {
    matches!(
        path.extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
            .as_str(),
        "mp3" | "wav" | "ogg" | "m4a" | "aac" | "flac" | "mp4" | "webm"
    )
}

/// 预览候选：`od.preview.entry` → `od.context.assets` 里的 HTML →
/// `od.useCase.exampleOutputs` → 一批约定文件名。
fn preview_candidates(record: &InstalledPlugin) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |raw: &str| {
        let trimmed = raw.trim_start_matches("./").to_string();
        if !trimmed.is_empty() && !candidates.contains(&trimmed) {
            candidates.push(trimmed);
        }
    };
    let od = record.manifest.get("od").unwrap_or(&Value::Null);
    if let Some(entry) = od.get("preview").and_then(|preview| preview.get("entry")).and_then(Value::as_str) {
        push(entry);
    }
    if let Some(assets) = od.get("context").and_then(|context| context.get("assets")).and_then(Value::as_array) {
        for asset in assets.iter().filter_map(Value::as_str) {
            if has_html_ext(asset) {
                push(asset);
            }
        }
    }
    if let Some(outputs) = od
        .get("useCase")
        .and_then(|use_case| use_case.get("exampleOutputs"))
        .and_then(Value::as_array)
    {
        for output in outputs {
            if let Some(path) = output.get("path").and_then(Value::as_str)
                && has_html_ext(path)
            {
                push(path);
            }
        }
    }
    for fallback in [
        "preview/index.html",
        "index.html",
        "examples/index.html",
        "assets/index.html",
        "assets/preview.html",
        "assets/example.html",
        "assets/example-slides.html",
        "assets/template.html",
        "public/index.html",
        "dist/index.html",
    ] {
        push(fallback);
    }
    candidates
}

/// `.html` / `.htm` 判断。
fn has_html_ext(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.ends_with(".html") || lower.ends_with(".htm")
}

/// 插件目录下第一批 HTML（`discoverPluginHtmlAssets`）。
fn discover_html_assets(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for dir in ["", "assets", "public", "dist", "examples", "preview", "templates"] {
        let target = if dir.is_empty() { root.to_path_buf() } else { root.join(dir) };
        let Ok(entries) = std::fs::read_dir(&target) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if entry.path().is_file() && has_html_ext(&name) {
                found.push(if dir.is_empty() { name } else { format!("{dir}/{name}") });
            }
        }
    }
    found
}

/// 沙箱化 HTML 响应（`servePluginSandboxedHtml` 的核心行为）。
fn serve_html_document(record: &InstalledPlugin, relative: &str) -> Response {
    let root = PathBuf::from(&record.fs_path);
    let full = root.join(relative);
    if !stays_inside(&root, &full) {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response();
    }
    let Ok(metadata) = std::fs::metadata(&full) else {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response();
    };
    if !metadata.is_file() {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response();
    }
    if metadata.len() > ASSET_LIMIT_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            axum::Json(json!({ "error": "preview asset too large" })),
        )
            .into_response();
    }
    let Ok(raw) = std::fs::read_to_string(&full) else {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response();
    };
    let document_dir = Path::new(relative)
        .parent()
        .map(|parent| parent.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let rewritten = rewrite_plugin_asset_urls(&raw, &record.id, &document_dir);
    let mut response = Response::new(Body::from(rewritten));
    let out = response.headers_mut();
    out.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(PLUGIN_CSP));
    out.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response
}

/// 把文档里的相对引用改写到 `/api/plugins/<id>/asset/...`，并注入 `<base>`。
///
/// 上游还会内联 `@font-face` 的本地字体、把外链换成 `asset-cache` 代理；
/// 本地预览没有外网素材时两者都是无操作，本轮先只做「相对路径改写 + base 注入」。
fn rewrite_plugin_asset_urls(html: &str, plugin_id: &str, base_dir: &str) -> String {
    let encoded_id = encode_path_segment(plugin_id);
    let safe_base = if base_dir == "." { "" } else { base_dir };
    let asset_url = |value: &str| -> Option<String> {
        let trimmed = value.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('/')
            || trimmed.starts_with("//")
            || trimmed.contains('\0')
            || is_absolute_url(trimmed)
        {
            return None;
        }
        let split_at = trimmed.find(['?', '#']);
        let (relative, suffix) = match split_at {
            Some(index) => (&trimmed[..index], &trimmed[index..]),
            None => (trimmed, ""),
        };
        let normalized = normalize_posix(&format!("{safe_base}/{relative}"));
        if normalized == "."
            || normalized == ".."
            || normalized.starts_with("../")
            || normalized.starts_with('/')
        {
            return None;
        }
        Some(format!(
            "/api/plugins/{encoded_id}/asset/{normalized}{suffix}"
        ))
    };

    // 1. `src` / `href` / `poster` 属性。
    let with_attrs = replace_attributes(html, asset_url);
    // 2. `<style>` 里的 `url(...)`。
    let with_styles = replace_style_urls(&with_attrs, asset_url);

    let directory = if safe_base.is_empty() {
        String::new()
    } else {
        safe_base
            .split('/')
            .map(encode_path_segment)
            .collect::<Vec<_>>()
            .join("/")
            + "/"
    };
    let base_tag = format!("<base href=\"/api/plugins/{encoded_id}/asset/{directory}\">");
    match find_head_open_end(&with_styles) {
        Some(index) => format!("{}{base_tag}{}", &with_styles[..index], &with_styles[index..]),
        None => format!("{base_tag}{with_styles}"),
    }
}

/// `<head ...>` 开标签结束位置（字节偏移，取 `>` 之后）。
fn find_head_open_end(html: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<head")?;
    let after = lower[start..].find('>')?;
    Some(start + after + 1)
}

/// 逐字符扫 `name="value"` 形式的属性并改写（保持其余字节不动）。
///
/// 逐字节拼接会把多字节 UTF-8 拆碎（`—` 会变成 `â`），所以非 ASCII 字符
/// 一律按整字符切片拷出去。
fn replace_attributes(html: &str, mapper: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let bytes = html.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some(ch) = html[index..].chars().next() else {
            break;
        };
        let ch_len = ch.len_utf8();
        if ch != '<' && !ch.is_whitespace() {
            out.push_str(&html[index..index + ch_len]);
            index += ch_len;
            continue;
        }
        out.push_str(&html[index..index + ch_len]);
        index += ch_len;
        // 尝试匹配 `(src|href|poster)` + `=` + 引号
        let rest = &html[index..];
        let lower = rest.to_ascii_lowercase();
        let matched = ["src", "href", "poster"].iter().find_map(|name| {
            lower
                .strip_prefix(name)
                .filter(|tail| tail.starts_with('='))
                .map(|tail| rest.len() - tail.len())
        });
        let Some(value_offset) = matched else {
            continue;
        };
        let mut cursor = index + value_offset + 1; // 跳过 `=`
        while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
            cursor += 1;
        }
        let Some(&quote) = bytes.get(cursor) else {
            continue;
        };
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        let value_start = cursor + 1;
        let Some(close_rel) = html[value_start..].find(quote as char) else {
            continue;
        };
        let value_end = value_start + close_rel;
        let original = &html[value_start..value_end];
        out.push_str(&html[index..value_start]);
        match mapper(original) {
            Some(rewritten) => out.push_str(&rewritten),
            None => out.push_str(original),
        }
        out.push(quote as char);
        index = value_end + 1;
    }
    out
}

/// `<style>` 块内的 `url(...)` 改写。
fn replace_style_urls(html: &str, mapper: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(html.len() + 64);
    let mut rest = html;
    while let Some(start) = rest.to_ascii_lowercase().find("<style") {
        let Some(open_end) = rest[start..].find('>') else {
            break;
        };
        let style_start = start + open_end + 1;
        let Some(close_rel) = rest[style_start..].to_ascii_lowercase().find("</style") else {
            break;
        };
        let style_end = style_start + close_rel;
        out.push_str(&rest[..style_start]);
        out.push_str(&rewrite_css_urls(&rest[style_start..style_end], &mapper));
        rest = &rest[style_end..];
    }
    out.push_str(rest);
    out
}

/// CSS 里的 `url(x)` / `url("x")` 改写。
fn rewrite_css_urls(css: &str, mapper: &impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(css.len());
    let lower = css.to_ascii_lowercase();
    let mut index = 0usize;
    while let Some(found) = lower[index..].find("url(") {
        let start = index + found;
        out.push_str(&css[index..start + 4]);
        let mut cursor = start + 4;
        let bytes = css.as_bytes();
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            out.push(bytes[cursor] as char);
            cursor += 1;
        }
        let quote = bytes.get(cursor).copied().filter(|ch| *ch == b'"' || *ch == b'\'');
        if let Some(quote) = quote {
            out.push(quote as char);
            cursor += 1;
        }
        let value_start = cursor;
        while cursor < bytes.len()
            && bytes[cursor] != b')'
            && !bytes[cursor].is_ascii_whitespace()
            && Some(bytes[cursor]) != quote
        {
            cursor += 1;
        }
        let value = &css[value_start..cursor];
        match mapper(value) {
            Some(rewritten) => out.push_str(&rewritten),
            None => out.push_str(value),
        }
        index = cursor;
    }
    out.push_str(&css[index..]);
    out
}

/// `scheme:` 开头的绝对 URL。
fn is_absolute_url(value: &str) -> bool {
    let Some(colon) = value.find(':') else {
        return false;
    };
    let scheme = &value[..colon];
    !scheme.is_empty()
        && scheme.chars().next().map(|ch| ch.is_ascii_alphabetic()).unwrap_or(false)
        && scheme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

/// POSIX 风格路径归一化（`path.posix.normalize` 的最小实现）。
fn normalize_posix(input: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in input.split('/') {
        match part {
            "" | "." => continue,
            ".." => {
                if matches!(parts.last(), Some(&"..")) || parts.is_empty() {
                    parts.push("..");
                } else {
                    parts.pop();
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// 路径段百分号编码（保留 `A-Za-z0-9-_.!~*'()`）。
fn encode_path_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `GET /api/plugins/:id/preview`
pub async fn plugin_preview(State(state): State<Arc<AppState>>, AxumPath(id): AxumPath<String>) -> Response {
    let Some(record) = load_plugin(&state, &id) else {
        return plugin_not_found();
    };
    let mut candidates = preview_candidates(&record);
    let discovered = discover_html_assets(Path::new(&record.fs_path));
    for relative in discovered {
        if !candidates.contains(&relative) {
            candidates.push(relative);
        }
    }
    for relative in candidates {
        if relative.contains("..") || relative.starts_with('/') || relative.contains('\0') {
            continue;
        }
        let full = Path::new(&record.fs_path).join(&relative);
        if !full.is_file() {
            continue;
        }
        return serve_html_document(&record, &relative);
    }
    (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response()
}

/// `GET /api/plugins/:id/example/:name`
pub async fn plugin_example(
    State(state): State<Arc<AppState>>,
    AxumPath((id, name)): AxumPath<(String, String)>,
) -> Response {
    if name.is_empty() || name.contains(['\\', '/', '\0']) || name.contains("..") {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": "invalid example name" }))).into_response();
    }
    let Some(record) = load_plugin(&state, &id) else {
        return plugin_not_found();
    };
    let outputs = record
        .manifest
        .get("od")
        .and_then(|od| od.get("useCase"))
        .and_then(|use_case| use_case.get("exampleOutputs"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let matched = outputs.iter().find_map(|output| {
        let path = output.get("path").and_then(Value::as_str)?;
        let segments: Vec<&str> = path.split(['\\', '/']).filter(|part| !part.is_empty()).collect();
        let base = *segments.last()?;
        let stem = base.rsplit_once('.').map(|(head, _)| head).unwrap_or(base);
        let parent = if segments.len() >= 2 {
            Some(segments[segments.len() - 2])
        } else {
            None
        };
        let mut candidates: Vec<&str> = vec![base, stem];
        if let Some(parent) = parent {
            candidates.push(parent);
        }
        if let Some(title) = output.get("title").and_then(Value::as_str) {
            candidates.push(title);
        }
        candidates.contains(&name.as_str()).then(|| path.to_string())
    });
    let candidates = matched
        .map(|path| vec![path])
        .unwrap_or_else(|| vec![format!("examples/{name}/index.html"), format!("examples/{name}.html")]);
    for relative in candidates {
        if relative.contains("..") || relative.starts_with('/') || relative.contains('\0') {
            continue;
        }
        if Path::new(&record.fs_path).join(&relative).is_file() {
            return serve_html_document(&record, &relative);
        }
    }
    (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "preview not found" }))).into_response()
}

/// `GET /api/marketplaces`
pub async fn marketplaces_list(State(state): State<Arc<AppState>>) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match marketplaces::list(&connection) {
        Ok(rows) => {
            let list: Vec<Value> = rows.iter().map(Marketplace::to_json).collect();
            cacheable(axum::Json(json!({ "marketplaces": list })).into_response())
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `GET /api/marketplaces/:id`
pub async fn marketplace_detail(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match marketplaces::get(&connection, &id) {
        Ok(Some(row)) => cacheable(axum::Json(row.to_json()).into_response()),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": "marketplace not found" })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `GET /api/marketplaces/:id/plugins`
pub async fn marketplace_plugins(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match marketplaces::get(&connection, &id) {
        Ok(Some(row)) => {
            let plugins = row
                .manifest
                .get("plugins")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            cacheable(axum::Json(json!({ "plugins": plugins })).into_response())
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": "marketplace not found" })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// 随包根（绝对路径；`fsPath` / `source` 与上游同样写成绝对路径）。
///
/// Windows 的 `canonicalize` 会返回 `\\?\D:\...` 形式，上游是普通绝对路径，
/// 这里把 UNC 前缀去掉，避免落库字符串与上游不一致。
/// 拆包预览清单的绝对路径（`assets-vendor/plugins/plugin-previews/manifest.json`）。
fn previews_dir() -> PathBuf {
    crate::paths::asset(super::PREVIEWS_MANIFEST)
}

pub fn bundled_root() -> PathBuf {
    let bundled = crate::paths::asset(BUNDLED_PLUGINS_DIR);
    let root = std::fs::canonicalize(&bundled).unwrap_or(bundled);
    let text = root.display().to_string();
    let stripped = text.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(text);
    PathBuf::from(stripped)
}
