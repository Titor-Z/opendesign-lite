//! `<question-form>` 的可渲染性判定。
//!
//! 一比一移植上游 `packages/contracts/src/api/question-form-markup.ts` 中
//! 不依赖协议跳过区间的部分：开标签识别、正文可渲染性（JSON 语法与旧式
//! 子标签语法）、闭合标签查找。
//!
//! 单位约定：上游用 JS 字符串下标（UTF-16 码元），本实现返回 **UTF-8 字节
//! 偏移**。Rust 里所有切片都按字节，调用方只要一致地按字节切就没有语义差异。

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

fn open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)<(question-form|ask-question)\b[^>]*>").expect("开标签正则"))
}

fn fence_head_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^```(?:json)?\s*").expect("围栏头正则"))
}

fn fence_tail_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)```\s*$").expect("围栏尾正则"))
}

fn child_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)<(question-select|question-text)\b([^>]*?)(/?)>").expect("子标签正则")
    })
}

fn option_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)<option\b([^>]*)>(.*?)</option\s*>").expect("选项正则"))
}

fn any_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<[^>]+>").expect("任意标签正则"))
}

/// 文本里是否出现了 question-form 的开标签（含 `<ask-question>` 别名）。
pub fn has_question_form_open_tag(text: &str) -> bool {
    open_re().is_match(text)
}

/// 正文是否可渲染。
///
/// 语法与网页解析器的 `parseForm` 完全一致：规范 JSON（可带围栏，对象或裸数组），
/// 或旧式 `question-select` / `question-text` 子标签语法。两者都不成立时返回
/// `false`，界面按安全错误兜底处理（不渲染表单）。
pub fn question_form_body_is_renderable(body: &str) -> bool {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return false;
    }
    let without_head = fence_head_re().replace(trimmed, "");
    let stripped = fence_tail_re()
        .replace(&without_head, "")
        .trim()
        .to_string();

    let Ok(data) = serde_json::from_str::<Value>(&stripped) else {
        return legacy_question_form_body_is_renderable(body);
    };

    let questions = match &data {
        Value::Array(items) => items.clone(),
        Value::Object(map) => match map.get("questions") {
            Some(Value::Array(items)) => items.clone(),
            _ => return false,
        },
        // null、字符串、数字、布尔都不是对象，直接判为不可渲染。
        _ => return false,
    };
    questions
        .iter()
        .any(|question| matches!(question, Value::Object(_) | Value::Array(_)))
}

/// 旧式子标签语法：只接受 `question-select` 与 `question-text` 这一封闭文法。
fn legacy_question_form_body_is_renderable(body: &str) -> bool {
    let mut cursor = 0usize;
    let mut question_count = 0usize;
    while let Some(captures) = child_tag_re().captures_at(body, cursor) {
        let whole = captures.get(0).expect("整段匹配必然存在");
        if !body[cursor..whole.start()].trim().is_empty() {
            return false;
        }
        let tag_name = captures
            .get(1)
            .map(|m| m.as_str().to_lowercase())
            .unwrap_or_default();
        let self_closing = captures.get(3).map(|m| m.as_str()) == Some("/");
        let open_end = whole.end();
        let mut next_cursor = open_end;
        let mut inner = "";
        if !self_closing {
            let close_tag = format!("</{tag_name}>");
            let close_index = find_question_form_close_tag(body, open_end, &close_tag);
            if close_index < 0 {
                return false;
            }
            let close_index = close_index as usize;
            inner = &body[open_end..close_index];
            next_cursor = close_index + close_tag.len();
        }
        if tag_name == "question-select" {
            if !legacy_select_options_are_renderable(inner) {
                return false;
            }
        } else if any_tag_re().is_match(inner) {
            return false;
        }
        question_count += 1;
        cursor = next_cursor;
    }
    question_count > 0 && body[cursor..].trim().is_empty()
}

/// `question-select` 内部只允许若干合法 `option`，其余文本与标签都不允许。
fn legacy_select_options_are_renderable(inner: &str) -> bool {
    let mut cursor = 0usize;
    let mut option_count = 0usize;
    let mut saw_leading_text = false;
    while let Some(captures) = option_re().captures_at(inner, cursor) {
        let whole = captures.get(0).expect("整段匹配必然存在");
        let between_raw = &inner[cursor..whole.start()];
        if any_tag_re().is_match(between_raw) {
            return false;
        }
        let between = between_raw.trim();
        if !between.is_empty() {
            if option_count > 0 || saw_leading_text {
                return false;
            }
            saw_leading_text = true;
        }
        let label = captures
            .get(2)
            .map(|m| m.as_str().trim())
            .unwrap_or_default();
        if label.is_empty() || any_tag_re().is_match(label) {
            return false;
        }
        option_count += 1;
        cursor = whole.end();
    }
    let trailing = &inner[cursor..];
    option_count > 0 && !any_tag_re().is_match(trailing) && trailing.trim().is_empty()
}

/// 在 `text` 中从 `from` 起查找闭合标签，返回字节偏移；找不到返回 `-1`。
///
/// 逐字符小写比较，而不是整串预先小写：某些码点小写后长度会变（例如 `İ`），
/// 预先小写会让偏移整体错位。
pub fn find_question_form_close_tag(text: &str, from: usize, close_tag: &str) -> isize {
    let close_lower = close_tag.to_lowercase();
    let close_len = close_tag.len();
    if from > text.len() {
        return -1;
    }
    let mut index = from;
    while index + close_len <= text.len() {
        if !text.is_char_boundary(index) {
            index += 1;
            continue;
        }
        if index + close_len <= text.len()
            && text.is_char_boundary(index + close_len)
            && text[index..index + close_len].to_lowercase() == close_lower
        {
            return index as isize;
        }
        index += 1;
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_json_object_and_bare_array() {
        assert!(question_form_body_is_renderable(
            r#"{"questions":[{"id":"a"}]}"#
        ));
        assert!(question_form_body_is_renderable(r#"[{"id":"a"}]"#));
        assert!(!question_form_body_is_renderable(r#"{"questions":[]}"#));
        assert!(!question_form_body_is_renderable("not json"));
        assert!(!question_form_body_is_renderable(""));
    }

    #[test]
    fn close_tag_uses_byte_offsets() {
        // 纯 ASCII：字节偏移与上游的字符下标一致。
        assert_eq!(find_question_form_close_tag("xxxx</b>", 4, "</b>"), 4);
        // 非 ASCII：这里返回字节偏移，与上游的 UTF-16 下标按单位区分。
        let text = "İİİ</b>";
        assert_eq!(find_question_form_close_tag(text, 0, "</b>"), 6);
    }
}
