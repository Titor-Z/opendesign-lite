//! 一轮运行的事件链：从流式事件累积成「可广播 + 可落库」的两种形态。
//!
//! 为什么需要：右侧「设计文件」面板与本轮产物卡片靠两条数据源——
//! * SSE 的 `agent` 载荷（`artifact_focus` / `done_key` …），决定**当场显示什么**；
//! * `messages.events_json` 与 `produced_files_json`，决定**刷新后还显示什么**。
//!
//! 之前两条都没接：只把纯文本写进 `content`，于是刷新后没有卡片、当轮也没有
//! `artifact_focus` 去打开文件。本模块把「事件 → 持久化形态」的映射集中到一处，
//! 并且只产出前端 `build-turn-blocks` 认识的那几种 `kind`。

use serde_json::{Value, json};

/// 累积一轮的持久化事件。
#[derive(Debug, Default)]
pub struct TurnEvents {
    events: Vec<Value>,
}

impl TurnEvents {
    /// 新建。
    pub fn new() -> Self {
        Self::default()
    }

    /// 正文增量：与上游一致，连续的 text 合并成同一条事件。
    pub fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(Value::Object(last)) = self.events.last_mut()
            && last.get("kind").and_then(Value::as_str) == Some("text")
        {
            let merged = format!(
                "{}{}",
                last.get("text").and_then(Value::as_str).unwrap_or_default(),
                text
            );
            last.insert("text".to_string(), Value::String(merged));
            return;
        }
        self.events.push(json!({ "kind": "text", "text": text }));
    }

    /// 思考增量：同样合并。
    pub fn push_thinking(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(Value::Object(last)) = self.events.last_mut()
            && last.get("kind").and_then(Value::as_str) == Some("thinking")
        {
            let merged = format!(
                "{}{}",
                last.get("text").and_then(Value::as_str).unwrap_or_default(),
                text
            );
            last.insert("text".to_string(), Value::String(merged));
            return;
        }
        self.events
            .push(json!({ "kind": "thinking", "text": text }));
    }

    /// 工具调用。
    pub fn push_tool(&mut self, name: &str) {
        self.events
            .push(json!({ "kind": "tool_use", "name": name }));
    }

    /// 状态标签（starting / thinking / …）。
    pub fn push_status(&mut self, label: &str) {
        self.events
            .push(json!({ "kind": "status", "label": label }));
    }

    /// 用量。
    pub fn push_usage(&mut self, input: u64, output: u64, cache_read: u64) {
        self.events.push(json!({
            "kind": "usage",
            "inputTokens": input,
            "outputTokens": output,
            "cacheReadInputTokens": cache_read,
        }));
    }

    /// 回合收尾：补 `done_key`（协议认证）与 `artifact_focus`（本轮该显示什么）。
    ///
    /// 两个都从**可见正文**里解析：`marker_stream` 只摘流式协议标记，
    /// `<od-focus>` / `<od-done>` 仍留在正文里（上游同样如此）。
    pub fn finish(&mut self, visible_text: &str) {
        if let Some(key) = parse_done_key(visible_text) {
            self.events.push(json!({ "kind": "done_key", "key": key }));
        }
        if let Some((open, show)) = parse_focus(visible_text) {
            self.events
                .push(artifact_focus_event(open.as_deref(), &show));
        }
    }

    /// 按前端载荷累积一条落库事件（类型名与 SSE 载荷一致）。
    pub fn record_payload(&mut self, payload: &Value) {
        match payload.get("type").and_then(Value::as_str) {
            Some("text_delta") => {
                if let Some(delta) = payload.get("delta").and_then(Value::as_str) {
                    self.push_text(delta);
                }
            }
            Some("thinking_delta") => {
                if let Some(delta) = payload.get("delta").and_then(Value::as_str) {
                    self.push_thinking(delta);
                }
            }
            Some("tool_use") => {
                if let Some(name) = payload.get("name").and_then(Value::as_str) {
                    self.push_tool(name);
                }
            }
            Some("status") => {
                if let Some(label) = payload.get("label").and_then(Value::as_str) {
                    self.push_status(label);
                }
            }
            Some("usage") => {
                let number = |key: &str| {
                    payload
                        .get("usage")
                        .and_then(|usage| usage.get(key))
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                };
                self.push_usage(
                    number("input_tokens"),
                    number("output_tokens"),
                    number("cached_read_tokens"),
                );
            }
            _ => {}
        }
    }

    /// 追加一条已构造好的事件（如 `produced_files` 之外的扩展点）。
    pub fn push_event(&mut self, event: Value) {
        self.events.push(event);
    }

    /// 取事件数组（落库用）。
    pub fn events(&self) -> &[Value] {
        &self.events
    }

    /// 序列化成 `events_json` 需要的字符串。
    pub fn to_json_string(&self) -> String {
        Value::Array(self.events.clone()).to_string()
    }
}

/// 构造 `artifact_focus` 事件（上游上限：`show` 最多 8 条）。
pub fn artifact_focus_event(open: Option<&str>, show: &[String]) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("kind".to_string(), json!("artifact_focus"));
    if let Some(open) = open.filter(|value| !value.is_empty()) {
        object.insert("open".to_string(), json!(open));
    }
    let trimmed: Vec<&String> = show
        .iter()
        .take(8)
        .filter(|item| !item.is_empty())
        .collect();
    if !trimmed.is_empty() {
        object.insert("show".to_string(), json!(trimmed));
    }
    Value::Object(object)
}

/// 解析 `<od-done key="…"/>`（也接受单引号与自闭合外无空格的写法）。
pub fn parse_done_key(text: &str) -> Option<String> {
    let start = text.find("<od-done")?;
    let rest = &text[start..];
    let attribute = rest.find("key=")?;
    let after = &rest[attribute + 4..];
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &after[1..];
    let end = body.find(quote)?;
    let key = body[..end].trim();
    if key.is_empty() {
        None
    } else {
        Some(key.to_string())
    }
}

/// 解析 `<od-focus open="…" show="a,b"/>`；两个属性都可缺省。
pub fn parse_focus(text: &str) -> Option<(Option<String>, Vec<String>)> {
    let start = text.find("<od-focus")?;
    let rest = &text[start..];
    let end = rest.find('>')?;
    let tag = &rest[..end];
    let open = attribute_value(tag, "open");
    let show = attribute_value(tag, "show")
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if open.is_none() && show.is_empty() {
        return None;
    }
    Some((open, show))
}

/// 取标签属性值（支持双引号与单引号）。
fn attribute_value(tag: &str, name: &str) -> Option<String> {
    let pattern = format!("{name}=");
    let index = tag.find(&pattern)?;
    let after = &tag[index + pattern.len()..];
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &after[1..];
    let end = body.find(quote)?;
    let value = body[..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_text_merges_into_one_event() {
        let mut events = TurnEvents::new();
        events.push_text("你好");
        events.push_text("，世界");
        assert_eq!(events.events().len(), 1);
        assert_eq!(events.events()[0]["text"], "你好，世界");
    }

    #[test]
    fn tool_and_status_are_separate_events() {
        let mut events = TurnEvents::new();
        events.push_status("thinking");
        events.push_tool("write");
        events.push_text("ok");
        let kinds: Vec<&str> = events
            .events()
            .iter()
            .map(|event| event["kind"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(kinds, vec!["status", "tool_use", "text"]);
    }

    #[test]
    fn done_key_is_extracted_from_visible_text() {
        assert_eq!(
            parse_done_key("Done.\n<od-done key=\"abcd\"/>"),
            Some("abcd".to_string())
        );
        assert_eq!(
            parse_done_key("<od-done key='x1' />"),
            Some("x1".to_string())
        );
        assert_eq!(parse_done_key("no marker here"), None);
        assert_eq!(parse_done_key("<od-done key=\"\"/>"), None);
    }

    #[test]
    fn focus_is_extracted_with_open_and_show() {
        let (open, show) =
            parse_focus("<od-focus open=\"index.html\" show=\"a.html,b.html\"/>").expect("解析");
        assert_eq!(open.as_deref(), Some("index.html"));
        assert_eq!(show, vec!["a.html".to_string(), "b.html".to_string()]);

        // show 超过 8 条在**构造事件时**截断（上游 MAX_ARTIFACT_FOCUS_SHOW）。
        let many: Vec<String> = (0..12).map(|index| format!("f{index}.html")).collect();
        let event = artifact_focus_event(None, &many);
        assert_eq!(event["show"].as_array().expect("数组").len(), 8);
    }

    #[test]
    fn empty_focus_is_ignored() {
        assert!(parse_focus("<od-focus/>").is_none());
        assert!(parse_focus("普通文本").is_none());
    }

    #[test]
    fn finish_appends_done_key_and_focus_in_order() {
        let mut events = TurnEvents::new();
        events.push_text("做完了");
        events.finish("做完了<od-done key=\"k1\"/><od-focus open=\"index.html\"/>");
        let kinds: Vec<&str> = events
            .events()
            .iter()
            .map(|event| event["kind"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(kinds, vec!["text", "done_key", "artifact_focus"]);
    }
}
