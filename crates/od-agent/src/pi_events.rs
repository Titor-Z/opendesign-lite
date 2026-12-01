//! `pi --mode rpc` 事件映射。
//!
//! 真值来自 `parity/record-pi.mjs` 录下的**真实会话**
//! （`tests/fixtures/pi-session.jsonl`，45 条，模型 `XingChenAGI/Xing4.1-Preview`）。
//! 下面这些形状全部是从那段录制里读出来的，不是猜的：
//!
//! ```text
//! response            → 对某条命令的应答（含 success / data.disposition）
//! agent_start         → 一次运行开始
//! turn_start/turn_end → 一轮对话开始/结束
//! message_start       → 一条消息开始（system / user / assistant）
//! message_end         → 一条消息结束
//! message_update      → 增量：assistantMessageEvent + usage
//!     .type = thinking_start | thinking_delta | thinking_end
//!           | text_start | text_delta | text_end
//! agent_end / agent_settled → 运行结束（后者是「一切都停了」）
//! extension_ui_request → 扩展 UI 侧信道（setStatus/setWidget/notify），与本轮无关
//! ```
//!
//! 一个真坑：向 pi 发提示词的命令字段是 **`message`**，不是 `prompt`
//! （上游 `session.ts` 的 `sendPromptCommand`）。写成 `prompt` 时 pi 会在内部
//! 对 `undefined` 调 `startsWith`，只能收到 `success:false` 的应答。

use serde_json::Value;

/// 从 pi 事件里抽出来的、我们关心的那部分。
#[derive(Debug, Clone, PartialEq)]
pub enum PiEvent {
    /// 应答：命令 id、命令名、是否成功。
    Response {
        /// 命令名（`prompt` / `switch_session` …）。
        command: String,
        /// 是否成功。
        success: bool,
        /// 失败原因。
        error: Option<String>,
    },
    /// 一次运行开始。
    AgentStarted,
    /// 一轮开始。
    TurnStarted,
    /// 一轮结束。
    ///
    /// `stop_reason` 来自 `turn_end.message.stopReason`（录制里的正常值是 `"stop"`）。
    /// 截断判定要用它：`od-verify` 的 `stop_reason_is_truncation` 认的是
    /// `max_tokens` / `max_output_tokens`；pi 在截断时到底报 `length` 还是
    /// `max_tokens` **尚未用真实截断会话验证**，见 `docs/Taolun.md`。
    TurnEnded {
        /// 停止原因。
        stop_reason: Option<String>,
    },
    /// 思考增量。
    ThinkingDelta(String),
    /// 正文增量。
    TextDelta(String),
    /// 工具调用（形状尚未在录制中覆盖，先保留名称）。
    ToolUse {
        /// 工具名。
        name: String,
    },
    /// 用量更新。
    Usage {
        /// 输入 token。
        input: u64,
        /// 输出 token。
        output: u64,
        /// 缓存命中读取。
        cache_read: u64,
    },
    /// 运行结束。
    AgentEnded,
    /// 扩展 UI 侧信道；调用方应当忽略或另行应答。
    ExtensionUi {
        /// 方法名。
        method: String,
    },
}

/// 从一行的 `message_update` 里取 `assistantMessageEvent`。
fn assistant_event(raw: &Value) -> Option<&Value> {
    raw.get("assistantMessageEvent")
}

fn as_u64(value: Option<&Value>) -> u64 {
    value.and_then(Value::as_u64).unwrap_or(0)
}

/// 把一条原始事件映射成 `PiEvent`；与本轮无关的事件返回 `None`。
pub fn map_event(raw: &Value) -> Option<PiEvent> {
    let kind = raw.get("type")?.as_str()?;
    match kind {
        "response" => Some(PiEvent::Response {
            command: raw
                .get("command")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            success: raw.get("success").and_then(Value::as_bool).unwrap_or(false),
            error: raw
                .get("error")
                .and_then(Value::as_str)
                .map(|value| value.to_string()),
        }),
        "agent_start" => Some(PiEvent::AgentStarted),
        "turn_start" => Some(PiEvent::TurnStarted),
        "turn_end" => Some(PiEvent::TurnEnded {
            stop_reason: raw
                .get("message")
                .and_then(|message| message.get("stopReason"))
                .and_then(Value::as_str)
                .map(|value| value.to_string()),
        }),
        "agent_end" | "agent_settled" => Some(PiEvent::AgentEnded),
        "message_update" => {
            let event = assistant_event(raw)?;
            let event_kind = event.get("type").and_then(Value::as_str)?;
            match event_kind {
                "thinking_delta" => Some(PiEvent::ThinkingDelta(
                    event
                        .get("delta")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                )),
                "text_delta" => Some(PiEvent::TextDelta(
                    event
                        .get("delta")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                )),
                "tool_use_start" | "tool_use_delta" | "tool_use_end" => Some(PiEvent::ToolUse {
                    name: event
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                }),
                // start/end 只是边界标记，没有内容要转发。
                _ => {
                    let usage = raw.get("usage");
                    usage.map(|usage| PiEvent::Usage {
                        input: as_u64(usage.get("input")),
                        output: as_u64(usage.get("output")),
                        cache_read: as_u64(usage.get("cacheRead")),
                    })
                }
            }
        }
        "extension_ui_request" => Some(PiEvent::ExtensionUi {
            method: raw
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }),
        _ => None,
    }
}

/// 把一段原始行（逐行 JSON）映射成事件序列。
pub fn map_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<PiEvent> {
    let mut out = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(raw) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(event) = map_event(&raw) {
            out.push(event);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实录制：45 条事件，来自 `XingChenAGI/Xing4.1-Preview`。
    const SESSION: &str = include_str!("../tests/fixtures/pi-session.jsonl");

    fn events() -> Vec<PiEvent> {
        map_lines(SESSION.lines())
    }

    #[test]
    fn recorded_session_starts_with_successful_prompt_response() {
        // 录制里前面还有若干 extension_ui_request（扩展上报状态），
        // 第一条「协议事件」才是 prompt 的应答。
        let first = events()
            .into_iter()
            .find(|event| !matches!(event, PiEvent::ExtensionUi { .. }))
            .expect("至少一条协议事件");
        assert_eq!(
            first,
            PiEvent::Response {
                command: "prompt".to_string(),
                success: true,
                error: None,
            }
        );
    }

    #[test]
    fn recorded_session_has_one_run_and_one_turn() {
        let events = events();
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, PiEvent::AgentStarted))
                .count(),
            1
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, PiEvent::TurnStarted))
                .count(),
            1
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, PiEvent::AgentEnded))
                .count(),
            2,
            "agent_end 与 agent_settled 都表示运行结束"
        );
    }

    #[test]
    fn thinking_deltas_concatenate_into_the_expected_prefix() {
        let thinking: String = events()
            .into_iter()
            .filter_map(|event| match event {
                PiEvent::ThinkingDelta(text) => Some(text),
                _ => None,
            })
            .collect();
        assert!(thinking.matches(char::is_alphabetic).count() > 20);
        assert!(
            thinking.starts_with("The user wants"),
            "实际开头：{thinking}"
        );
    }

    #[test]
    fn usage_is_carried_on_the_first_measurement() {
        let events = events();
        let usage = events
            .iter()
            .find_map(|event| match event {
                PiEvent::Usage {
                    input, cache_read, ..
                } => Some((*input, *cache_read)),
                _ => None,
            })
            .expect("录制里有 usage");
        assert_eq!(usage, (22, 3008));
    }

    #[test]
    fn extension_ui_requests_are_reported_not_swallowed_silently() {
        let events = events();
        let ui = events
            .iter()
            .filter(|event| matches!(event, PiEvent::ExtensionUi { .. }))
            .count();
        assert!(ui >= 5, "录制里有 {ui} 条 UI 侧信道事件");
    }

    #[test]
    fn turn_end_carries_the_stop_reason() {
        let reason = events().into_iter().find_map(|event| match event {
            PiEvent::TurnEnded { stop_reason } => stop_reason,
            _ => None,
        });
        assert_eq!(reason.as_deref(), Some("stop"), "录制里的正常结束");
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let events = map_lines(["not json", "", "{\"type\":\"agent_start\"}"]);
        assert_eq!(events, vec![PiEvent::AgentStarted]);
    }
}
