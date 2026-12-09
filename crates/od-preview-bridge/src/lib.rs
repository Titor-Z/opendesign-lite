//! URL 预览页的注入层：把上游 `/raw` 的桥脚本按同样的顺序插进 HTML。
//!
//! 桥脚本本体不是手抄的：`assets/*.html` 由 `parity/extract-preview-bridges.mjs`
//! 从上游运行时的真实响应切下来（`parity/verify-preview-bridges.mjs` 校验逐字节），
//! 这里只负责**判定、顺序、插入点**与标题清洗。
//!
//! 尚未覆盖（已登记在 `rust/REPLAY.md`）：
//! * `<base data-od-project-preview-base>` + `data-od-preview-base-bridge`：
//!   内容随项目/令牌/过期时间变化，属于 `preview-url` 子系统，需要先做那个端点；
//! * `observability` / `focus` / `redirect` / `sandbox` / `buildfocus` 五类桥与
//!   `motionSourcePlayer`：模板含构建期插值，需要先用同样的抽取流程落资产。

/// 尾部桥（注入到 `</body>` 之前）。
const SCROLL_BRIDGE: &str = include_str!("../assets/scroll.html");
/// 尾部桥：元素选择与评论锚点。
const SELECTION_BRIDGE: &str = include_str!("../assets/selection.html");
/// 尾部桥：截图/导出用的快照。
const SNAPSHOT_BRIDGE: &str = include_str!("../assets/snapshot.html");

/// 可见性守则：`[hidden]` 默认不显示（上游 `buildPreviewVisibilityGuard`）。
const VISIBILITY_GUARD: &str = "<style data-od-preview-hidden-guard>:root [hidden]:where(:not([hidden=\"until-found\" i])) { display: none; }</style>";

/// 一次注入请求。
#[derive(Debug, Clone, Copy, Default)]
pub struct InjectionRequest<'a> {
    /// 请求里 `odPreviewBridge` 的取值（可重复），顺序即上游 `req.query` 的形态。
    pub bridges: &'a [&'a str],
    /// `odMotionPreview=1`。
    pub motion_preview: bool,
}

impl<'a> InjectionRequest<'a> {
    /// 判断是否请求了某个桥（上游按值精确比较）。
    pub fn wants(&self, name: &str) -> bool {
        self.bridges.contains(&name)
    }
}

/// 按上游顺序把桥脚本与守则注入 HTML；非 HTML 内容原样返回。
///
/// 上游顺序（`applyUrlPreviewBridgesToHtml`）：head 里先插守则，body 前依次
/// 插 scroll → selection → snapshot（每次插入都在 `</body>` 之前，所以后插的
/// 反而更靠前；上游是逐次前置，这里保持同样语义）。
pub fn inject(html: &str, mime: &str, request: InjectionRequest<'_>) -> String {
    if !mime.to_ascii_lowercase().starts_with("text/html") {
        return html.to_string();
    }
    let wanted = [
        ("scroll", SCROLL_BRIDGE),
        ("selection", SELECTION_BRIDGE),
        ("snapshot", SNAPSHOT_BRIDGE),
    ];
    if !request.bridges.iter().any(|value| {
        wanted.iter().any(|(name, _)| name == value)
    }) && !request.motion_preview
    {
        return html.to_string();
    }

    let mut output = sanitize_title(html);
    output = inject_after_head_open(&output, VISIBILITY_GUARD);
    for (name, bridge) in wanted {
        if request.wants(name) {
            output = inject_before_body_close(&output, bridge);
        }
    }    output
}

/// 在 `<head ...>` 之后插入内容；找不到 head 就插到最前面。
///
/// 只认**真正的** `<head` 开标签：跳过注释与 `script`/`style` 里的文本，
/// 避免把作者正文里的 `<head>` 当成注入点。
fn inject_after_head_open(html: &str, injection: &str) -> String {
    match find_tag_end(html, "<head") {
        Some(end) => format!("{}{}{}", &html[..end], injection, &html[end..]),
        None => format!("{injection}{html}"),
    }
}

/// 在最后的 `</body>` 之前插入内容；已有同名桥时跳过（与上游一致）。
fn inject_before_body_close(html: &str, injection: &str) -> String {
    // 上游用 `<script data-od-url-…-bridge` 作为幂等标记。
    if let Some(marker_end) = injection.find('>') {
        let marker = &injection[..marker_end];
        if html.contains(marker) {
            return html.to_string();
        }
    }
    insert_before_body_close(html, injection)
}

/// 往文档里插一段脚本：`</body>` 前，找不到 body 闭合就追加到末尾。
///
/// 公开给 `od-comment-bridge` 复用：两处注入的插入点规则相同（上游
/// `injectBeforeBodyClose`），各写一份就会漂移。
pub fn insert_before_body_close(html: &str, injection: &str) -> String {
    match find_real_tag(html, "</body") {
        Some(at) => format!("{}{}{}", &html[..at], injection, &html[at..]),
        None => format!("{html}{injection}"),
    }
}

/// 找 `<name` 开标签的 `>` 之后的位置（返回插入点）。
fn find_tag_end(html: &str, open: &str) -> Option<usize> {
    let start = find_real_tag(html, open)?;
    let mut quote: Option<char> = None;
    for (offset, ch) in html[start..].char_indices() {
        match (quote, ch) {
            (Some(active), current) if current == active => quote = None,
            (Some(_), _) => {}
            (None, '"') | (None, '\'') => quote = Some(ch),
            (None, '>') => return Some(start + offset + 1),
            (None, _) => {}
        }
    }
    None
}

/// 找真正的标签起点：跳过 HTML 注释与 `script`/`style` 的原文区。
fn find_real_tag(html: &str, needle: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let target = needle.to_ascii_lowercase();
    let mut index = 0usize;
    while let Some(relative) = lower[index..].find(&target) {
        let at = index + relative;
        let in_comment = lower[..at].rfind("<!--").is_some_and(|open| {
            lower[open..at].find("-->").is_none()
        });
        let inside_raw_text = ["<script", "<style"].iter().any(|tag| {
            lower[..at].rfind(tag).is_some_and(|open| {
                lower[open..at].find(&format!("</{}", &tag[1..])).is_none()
            })
        });
        if !in_comment && !inside_raw_text {
            return Some(at);
        }
        index = at + target.len();
    }
    None
}

/// 标题清洗（上游 `daemonSanitizeTitleInDoc` + `daemonSanitizePreviewTitle`）。
///
/// 只处理 head 里的那个 `<title>`：去掉前导 `~$`、把 `:#%&*{}\<>?/+|"` 的连续段
/// 压成一个 `-`、首尾去空格。实体解码只覆盖常见的具名与数字实体。
pub fn sanitize_title(html: &str) -> String {
    let head_end = find_real_tag(html, "</head").unwrap_or(html.len());
    let Some(title_at) = find_real_tag(html, "<title") else {
        return html.to_string();
    };
    if title_at >= head_end {
        return html.to_string();
    }
    let Some(open_end) = find_tag_end(html, "<title") else {
        return html.to_string();
    };
    // 标题的收尾按 raw-text 规则：`</title >` 也算，`</title-page>` 不算。
    let close_at = html[open_end..]
        .to_ascii_lowercase()
        .find("</title")
        .map(|offset| open_end + offset);
    let Some(close_at) = close_at else {
        return html.to_string();
    };
    let Some(close_end) = find_tag_end(&html[close_at..], "</title") else {
        return html.to_string();
    };
    let raw_title = &html[open_end..close_at];
    let safe = sanitize_preview_title(&decode_entities(raw_title));
    format!(
        "{}{}{}{}",
        &html[..open_end],
        safe,
        &html[close_at..close_at + close_end],
        &html[close_at + close_end..]
    )
}

/// 去掉前导 `~$`、把非法字符压成 `-`、裁剪空白。
fn sanitize_preview_title(text: &str) -> String {
    let mut result = text.trim().to_string();
    loop {
        let stripped = result.trim_start_matches("~$").trim().to_string();
        if stripped == result {
            break;
        }
        result = stripped;
    }
    let mut out = String::with_capacity(result.len());
    let mut in_run = false;
    for ch in result.chars() {
        if ":#%&*{}\\<>?/+|\"".contains(ch) {
            if !in_run {
                out.push('-');
                in_run = true;
            }
            continue;
        }
        in_run = false;
        out.push(ch);
    }
    out.trim().to_string()
}

/// 常见的具名实体与数字实体解码（上游有一张更大的表，见登记差异）。
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'&' {
            let ch = text[index..].chars().next().unwrap_or('\0');
            out.push(ch);
            index += ch.len_utf8();
            continue;
        }
        let rest = &text[index..];
        let (decoded, consumed) = decode_one_entity(rest);
        match decoded {
            Some(value) => {
                out.push_str(&value);
                index += consumed;
            }
            None => {
                out.push('&');
                index += 1;
            }
        }
    }
    out
}

/// 解一个实体，返回（解码结果，消费的字节数）。
fn decode_one_entity(text: &str) -> (Option<String>, usize) {
    for (entity, value) in [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'")] {
        if text.len() >= entity.len() && text[..entity.len()].eq_ignore_ascii_case(entity) {
            return (Some(value.to_string()), entity.len());
        }
    }
    let Some(semicolon) = text.find(';') else {
        return (None, 0);
    };
    let body = &text[1..semicolon];
    let code = match body.strip_prefix('#') {
        Some(hex) if hex.starts_with('x') || hex.starts_with('X') => {
            u32::from_str_radix(&hex[1..], 16).ok()
        }
        Some(decimal) => decimal.parse::<u32>().ok(),
        None => None,
    };
    match code.and_then(char::from_u32) {
        Some(value) => (Some(value.to_string()), semicolon + 1),
        None => (None, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 标题按上游规则清洗（录制样例：`Probe: Page/Title?` → `Probe- Page-Title-`）。
    #[test]
    fn title_is_sanitized_like_upstream() {
        let html = "<html><head><title>Probe: Page/Title?</title></head><body></body></html>";
        assert_eq!(
            sanitize_title(html),
            "<html><head><title>Probe- Page-Title-</title></head><body></body></html>"
        );
    }

    /// 前导 `~$` 会被反复去掉，`&amp;` 先解码再清洗（`&` 属于非法字符，会变成 `-`）。
    #[test]
    fn title_strips_office_prefix_and_decodes_entities() {
        let html = "<head><title>  ~$~$A &amp; B  </title></head>";
        assert!(sanitize_title(html).contains("<title>A - B</title>"));
    }

    /// body 里的 `<svg><title>` 不是文档标题，不能动。
    #[test]
    fn svg_title_is_untouched() {
        let html = "<head><title>ok</title></head><body><svg><title>a/b</title></svg></body>";
        assert!(sanitize_title(html).contains("<title>a/b</title>"));
    }

    /// 非 HTML 内容原样返回。
    #[test]
    fn non_html_is_untouched() {
        let html = "<p>hi</p>";
        let request = InjectionRequest {
            bridges: &["scroll"],
            motion_preview: false,
        };
        assert_eq!(inject(html, "text/css", request), html);
    }

    /// 三个桥都插在 `</body>` 之前，文档中顺序与上游插入顺序一致：
    /// scroll → selection → snapshot（每次插在 body 闭合前，后插的更靠后）。
    #[test]
    fn bridges_are_injected_in_upstream_order() {
        let html = "<html><head><title>x</title></head><body><p>hi</p></body></html>";
        let request = InjectionRequest {
            bridges: &["scroll", "selection", "snapshot"],
            motion_preview: false,
        };
        let out = inject(html, "text/html; charset=utf-8", request);
        let scroll_at = out.find("data-od-url-scroll-bridge").expect("scroll");
        let selection_at = out.find("data-od-url-selection-bridge").expect("selection");
        let snapshot_at = out.find("data-od-url-snapshot-bridge").expect("snapshot");
        assert!(scroll_at < selection_at && selection_at < snapshot_at);
        assert!(out.find("</body>").expect("body") > snapshot_at);
        assert!(out.contains(VISIBILITY_GUARD));
    }

    /// 没请求任何桥时不动文档（除标题清洗外）。
    #[test]
    fn nothing_requested_keeps_document() {
        let html = "<html><head><title>x</title></head><body></body></html>";
        let request = InjectionRequest::default();
        assert_eq!(inject(html, "text/html", request), html);
    }
}
