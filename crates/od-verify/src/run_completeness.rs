//! 运行完整性判定：截断、未完成清单、已认证 `<od-done>` 结论、交付证明。
//!
//! 一比一移植上游 `packages/contracts/src/api/run-completeness.ts` 中不依赖
//! question-form 扫描链的部分。依赖该链的 `turnEndedByAskingUser` /
//! `eventsEndedByAskingUser` / `eventsEndedWithUnfinishedWork` 尚未移植，
//! 见 `rust/ACCEPTANCE.md`。

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

/// 表示"生成被截断"的停止原因。
const TRUNCATION_STOP_REASONS: [&str; 2] = ["max_tokens", "max_output_tokens"];

fn fence_open_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // 与 JS 一致：`\w` 只含 ASCII 字母数字下划线。
    RE.get_or_init(|| Regex::new(r"^```(?:[A-Za-z0-9_][A-Za-z0-9_+-]*)?\s*$").expect("围栏行正则"))
}

fn fence_close_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^```\s*$").expect("围栏关闭正则"))
}

fn inline_code_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"`[^`]+`").expect("行内代码正则"))
}

fn todo_tool_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:todowrite|todo_write|update_plan|write_todos)$|(?:^|__)todo_?write$")
            .expect("清单工具名正则")
    })
}

/// 停止原因是否表示生成被中途截断。
pub fn stop_reason_is_truncation(stop_reason: Option<&str>) -> bool {
    match stop_reason {
        Some(reason) => TRUNCATION_STOP_REASONS.contains(&reason),
        None => false,
    }
}

/// 单个任务状态是否属于未完成。缺省状态视为未完成（与上游一致）。
pub fn todo_status_is_unfinished(status: Option<&str>) -> bool {
    status != Some("completed")
}

/// 渲染本轮完成标记。
pub fn render_done_marker(key: &str) -> String {
    format!("<od-done key=\"{key}\"/>")
}

/// 文本里是否存在本轮标记，且标记之后有可见结论。
pub fn text_has_authenticated_done_conclusion(text: Option<&str>, key: Option<&str>) -> bool {
    let Some(at) = authenticated_done_marker_index(text, key) else {
        return false;
    };
    let (Some(text), Some(key)) = (text, key) else {
        return false;
    };
    let after = at + render_done_marker(key).len();
    text.get(after..)
        .is_some_and(|tail| !tail.trim().is_empty())
}

/// 文本里是否存在本轮标记（不要求后面有结论）。
pub fn text_has_authenticated_done_marker(text: Option<&str>, key: Option<&str>) -> bool {
    authenticated_done_marker_index(text, key).is_some()
}

/// 找到第一个不在 Markdown 代码区内的标记字节偏移。
fn authenticated_done_marker_index(text: Option<&str>, key: Option<&str>) -> Option<usize> {
    let (Some(text), Some(key)) = (text, key) else {
        return None;
    };
    if key.is_empty() {
        return None;
    }
    let marker = render_done_marker(key);
    let skipped = markdown_code_ranges(text);
    let mut from = 0usize;
    while let Some(offset) = text[from..].find(&marker) {
        let at = from + offset;
        if !skipped.iter().any(|(start, end)| at >= *start && at < *end) {
            return Some(at);
        }
        from = at + marker.len();
    }
    None
}

/// 流式判定状态，对应上游 `AuthenticatedDoneCaptureState`。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthenticatedDoneCaptureState {
    /// 只保留标记长度减一的尾部，避免反复扫描全文。
    pub marker_tail: String,
    /// 已看到标记，正在等结论。
    pub awaiting_conclusion: bool,
    /// 结论已认证。
    pub authenticated_conclusion: bool,
}

/// 增量推进认证状态。
pub fn advance_authenticated_done_capture(
    full_visible_text: &str,
    delta: &str,
    key: &str,
    state: Option<&AuthenticatedDoneCaptureState>,
) -> AuthenticatedDoneCaptureState {
    let previous = state.cloned().unwrap_or_default();
    if previous.authenticated_conclusion || key.is_empty() || delta.is_empty() {
        return previous;
    }

    let marker = render_done_marker(key);
    let candidate = format!("{}{}", previous.marker_tail, delta);
    let marker_arrived = candidate.contains(&marker);
    let mut next = previous.clone();
    next.marker_tail = tail_chars(&candidate, marker.chars().count().saturating_sub(1));

    if marker_arrived && text_has_authenticated_done_marker(Some(full_visible_text), Some(key)) {
        if text_has_authenticated_done_conclusion(Some(full_visible_text), Some(key)) {
            next.authenticated_conclusion = true;
            next.awaiting_conclusion = false;
        } else {
            next.awaiting_conclusion = true;
        }
    } else if previous.awaiting_conclusion && !delta.trim().is_empty() {
        next.authenticated_conclusion = true;
        next.awaiting_conclusion = false;
    }
    next
}

/// 取末尾 n 个字符。
fn tail_chars(text: &str, count: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(count);
    chars[start..].iter().collect()
}

/// 持久化事件形态：`done_key` 事件提供 key，`text` 事件拼出正文。
pub fn events_have_authenticated_done_conclusion(events: Option<&Value>) -> bool {
    let Some(Value::Array(items)) = events else {
        return false;
    };
    let mut key = String::new();
    let mut text = String::new();
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        if key.is_empty()
            && record.get("kind").and_then(Value::as_str) == Some("done_key")
            && let Some(value) = record.get("key").and_then(Value::as_str)
        {
            key = value.trim().to_string();
        } else if record.get("kind").and_then(Value::as_str) == Some("text")
            && let Some(value) = record.get("text").and_then(Value::as_str)
        {
            text.push_str(value);
        }
    }
    text_has_authenticated_done_conclusion(Some(&text), Some(&key))
}

/// Markdown 代码区（围栏块与行内代码）的字节区间。
fn markdown_code_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut position = 0usize;
    let mut fence_start: Option<usize> = None;

    while position < text.len() {
        let eol = text[position..].find('\n').map(|offset| position + offset);
        let end = eol.unwrap_or(text.len());
        let line = &text[position..end];
        match fence_start {
            None => {
                if eol.is_some() && fence_open_line_re().is_match(line) {
                    fence_start = Some(position);
                }
            }
            Some(start) => {
                if eol.is_some() && fence_close_line_re().is_match(line) {
                    ranges.push((start, eol.unwrap_or(end) + 1));
                    fence_start = None;
                }
            }
        }
        match eol {
            None => break,
            Some(next) => position = next + 1,
        }
    }
    if let Some(start) = fence_start {
        ranges.push((start, text.len()));
    }

    for found in inline_code_re().find_iter(text) {
        let start = found.start();
        if !ranges
            .iter()
            .any(|(range_start, range_end)| start >= *range_start && start < *range_end)
        {
            ranges.push((start, found.end()));
        }
    }
    ranges
}

/// 清单快照里是否有未完成任务。非数组视为"没有清单"，即已完成。
pub fn todo_snapshot_has_unfinished_work(todos: Option<&Value>) -> bool {
    let Some(Value::Array(items)) = todos else {
        return false;
    };
    items.iter().any(|todo| match todo.as_object() {
        Some(record) => todo_status_is_unfinished(record.get("status").and_then(Value::as_str)),
        None => false,
    })
}

/// 工具名是否为清单写入（大小写不敏感，覆盖各家 runtime 的写法）。
pub fn is_todo_write_tool_name(name: Option<&str>) -> bool {
    match name {
        Some(value) => todo_tool_name_re().is_match(value),
        None => false,
    }
}

/// 从清单工具入参里取任务数组：优先 `todos`，其次 `plan`。
pub fn todo_items_from_todo_write_input(input: Option<&Value>) -> Option<Value> {
    let record = input?.as_object()?;
    if let Some(Value::Array(items)) = record.get("todos") {
        return Some(Value::Array(items.clone()));
    }
    if let Some(Value::Array(items)) = record.get("plan") {
        return Some(Value::Array(items.clone()));
    }
    None
}

/// 本轮是否以「把球抛回给用户」结束：可见文本渲染出了可填写的表单。
pub fn turn_ended_by_asking_user(text: Option<&str>) -> bool {
    match text {
        Some(value) => crate::chat_protocol::emitted_renderable_question_form(value),
        None => false,
    }
}

/// 持久化事件形态的 `turn_ended_by_asking_user`：拼接 `kind: 'text'` 事件。
pub fn events_ended_by_asking_user(events: Option<&Value>) -> bool {
    let Some(Value::Array(items)) = events else {
        return false;
    };
    let mut text = String::new();
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        if record.get("kind").and_then(Value::as_str) == Some("text")
            && let Some(value) = record.get("text").and_then(Value::as_str)
        {
            text.push_str(value);
        }
    }
    turn_ended_by_asking_user(Some(&text))
}

/// 持久化事件里是否「带着未完成的工作结束」。
///
/// 判定顺序就是优先级：截断 > 已认证完成声明 > 在问用户 > 最后一份清单快照。
pub fn events_ended_with_unfinished_work(events: Option<&Value>) -> bool {
    let Some(Value::Array(items)) = events else {
        return false;
    };
    // 截断优先：生成被中断时，任何清单状态都不算完成。
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        if record.get("kind").and_then(Value::as_str) == Some("usage")
            && stop_reason_is_truncation(record.get("stopReason").and_then(Value::as_str))
        {
            return true;
        }
    }
    if events_have_authenticated_done_conclusion(events) {
        return false;
    }
    if events_ended_by_asking_user(events) {
        return false;
    }
    for item in items.iter().rev() {
        let Some(record) = item.as_object() else {
            continue;
        };
        if record.get("kind").and_then(Value::as_str) != Some("tool_use")
            || !is_todo_write_tool_name(record.get("name").and_then(Value::as_str))
        {
            continue;
        }
        let items = todo_items_from_todo_write_input(record.get("input"));
        return todo_snapshot_has_unfinished_work(items.as_ref());
    }
    false
}

/// 是否具备显式文件证据：已终止、结果为 completed、交付有效。
pub fn strategy_task_proves_delivery(strategy_task: Option<&Value>) -> bool {
    let Some(record) = strategy_task.and_then(Value::as_object) else {
        return false;
    };
    record.get("terminal").and_then(Value::as_bool) == Some(true)
        && record.get("outcome").and_then(Value::as_str) == Some("completed")
        && record.get("deliverableValid").and_then(Value::as_bool) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "5e819e50c013db87";

    #[test]
    fn truncation_and_status_predicates() {
        assert!(stop_reason_is_truncation(Some("max_tokens")));
        assert!(!stop_reason_is_truncation(Some("end_turn")));
        assert!(todo_status_is_unfinished(None));
        assert!(!todo_status_is_unfinished(Some("completed")));
        assert!(todo_status_is_unfinished(Some("pending")));
    }

    #[test]
    fn fenced_marker_is_not_evidence() {
        let text = format!("```\n{}\n```\nAfter.", render_done_marker(KEY));
        assert!(!text_has_authenticated_done_marker(Some(&text), Some(KEY)));
    }

    #[test]
    fn tool_names_are_case_insensitive() {
        assert!(is_todo_write_tool_name(Some("Todowrite")));
        assert!(is_todo_write_tool_name(Some("mcp__server__todo_write")));
        assert!(!is_todo_write_tool_name(Some("TodoWriteExtra")));
    }
}
