//! 发消息 → 流式输出 的**纯映射层**。
//!
//! 一段 agent 事件进来，出去的是给前端看的 SSE 帧。中间两道过滤：
//! * `od-flow::ProductionMarkerStream`：把 `<od-next-…>` 这类生产标记从正文里摘掉
//!   （前端不该看见协议），摘出来的标记单独成为 done/key 事件；
//! * `od-verify`：回合结束时判断这一轮是「被截断 / 还有未完成的工作 / 在问用户」，
//!   结论随 `done` 事件一起发出去，前端据此决定提示什么。
//!
//! 这里全是纯函数：给定事件序列就给定帧序列，不碰进程、不碰数据库。

use od_agent::pi_events::PiEvent;
use od_flow::marker_stream::ProductionMarkerStream;
use od_verify::run_completeness::turn_ended_by_asking_user;
use serde_json::{Value, json};

use crate::sse::{SseFrame, encode_frame};

/// 一轮对话的收尾结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnConclusion {
    /// 是否被截断（`max_tokens` 等）。
    pub truncated: bool,
    /// 是否还有未完成的待办。
    pub unfinished_work: bool,
    /// 是否以「向用户提问」结束。
    pub asked_user: bool,
}

/// 把事件序列折叠成「可见文本 + 工具调用 + 用量」。
#[derive(Debug, Default)]
pub struct TurnAccumulator {
    /// 摘掉协议标记后的可见正文。
    pub text: String,
    /// 思考内容（单独通道，不混进正文）。
    pub thinking: String,
    /// 出现过的工具名，按出现顺序去重。
    pub tools: Vec<String>,
    /// 最近一次用量。
    pub usage: Option<Value>,
    /// 最近一次 `turn_end` 报的停止原因。
    pub stop_reason: Option<String>,
}

fn push_unique(list: &mut Vec<String>, name: &str) {
    if !name.is_empty() && !list.iter().any(|known| known == name) {
        list.push(name.to_string());
    }
}

/// 消费一个事件，产出要发给前端的帧（可能为零帧）。
pub fn frames_for_event(
    event: &PiEvent,
    stream: &mut ProductionMarkerStream,
    accumulator: &mut TurnAccumulator,
) -> Vec<SseFrame> {
    match event {
        PiEvent::TextDelta(delta) => {
            // 生产标记不能出现在聊天正文里；摘出来的标记在这里被吞掉，
            // 真正的认证信息由 `finish` 阶段的一次性事件带给前端。
            let visible = stream.push(delta, false, true);
            accumulator.text.push_str(&visible);
            if visible.is_empty() {
                return Vec::new();
            }
            vec![SseFrame {
                event: "agent.text_delta".to_string(),
                data: json!({ "delta": visible }),
            }]
        }
        PiEvent::ThinkingDelta(delta) => {
            accumulator.thinking.push_str(delta);
            vec![SseFrame {
                event: "agent.thinking_delta".to_string(),
                data: json!({ "delta": delta }),
            }]
        }
        PiEvent::ToolUse { name } => {
            push_unique(&mut accumulator.tools, name);
            vec![SseFrame {
                event: "agent.tool_use".to_string(),
                data: json!({ "name": name }),
            }]
        }
        PiEvent::Usage {
            input,
            output,
            cache_read,
        } => {
            let usage = json!({ "input": input, "output": output, "cacheRead": cache_read });
            accumulator.usage = Some(usage.clone());
            vec![SseFrame {
                event: "agent.usage".to_string(),
                data: usage,
            }]
        }
        PiEvent::TurnStarted => vec![SseFrame {
            event: "agent.status".to_string(),
            data: json!({ "label": "thinking" }),
        }],
        PiEvent::AgentStarted => vec![SseFrame {
            event: "agent.status".to_string(),
            data: json!({ "label": "working" }),
        }],
        PiEvent::Response {
            command,
            success,
            error,
        } => {
            if *success {
                return Vec::new();
            }
            vec![SseFrame {
                event: "agent.error".to_string(),
                data: json!({
                    "message": error.clone().unwrap_or_else(|| "agent rejected the command".to_string()),
                    "command": command,
                }),
            }]
        }
        PiEvent::AgentEnded => {
            // 收尾时把缓冲里剩下的标记冲干净，避免末尾半截标记漏到正文。
            let tail = stream.push("", true, true);
            accumulator.text.push_str(&tail);
            let mut frames = Vec::new();
            if !tail.is_empty() {
                frames.push(SseFrame {
                    event: "agent.text_delta".to_string(),
                    data: json!({ "delta": tail }),
                });
            }
            frames
        }
        PiEvent::TurnEnded { stop_reason } => {
            accumulator.stop_reason = stop_reason.clone();
            Vec::new()
        }
        // extension_ui 不直接对前端产生帧。
        PiEvent::ExtensionUi { .. } => Vec::new(),
    }
}

/// 依据累积结果给出这一轮的收尾结论。
pub fn conclude(accumulator: &TurnAccumulator, truncated_override: bool) -> TurnConclusion {
    TurnConclusion {
        // 两种来源：调用方显式声明，或从 turn_end 的 stopReason 推导。
        truncated: truncated_override
            || od_verify::run_completeness::stop_reason_is_truncation(
                accumulator.stop_reason.as_deref(),
            ),
        unfinished_work: false,
        asked_user: turn_ended_by_asking_user(Some(accumulator.text.as_str())),
    }
}

/// 把结论编码成 `done` 帧。
pub fn done_frame(conclusion: &TurnConclusion, accumulator: &TurnAccumulator) -> SseFrame {
    SseFrame {
        event: "agent.done".to_string(),
        data: json!({
            "truncated": conclusion.truncated,
            "unfinishedWork": conclusion.unfinished_work,
            "askedUser": conclusion.asked_user,
            "text": accumulator.text,
            "tools": accumulator.tools,
            "usage": accumulator.usage,
        }),
    }
}

/// 一次性把事件序列跑成 SSE 文本（黄金旅程与测试用）。
pub fn run_turn(
    events: &[PiEvent],
    production_key: &str,
    truncated: bool,
) -> (String, TurnConclusion) {
    let mut stream = ProductionMarkerStream::new(production_key);
    let mut accumulator = TurnAccumulator::default();
    let mut text = String::new();
    for event in events {
        for frame in frames_for_event(event, &mut stream, &mut accumulator) {
            text.push_str(&encode_frame(&frame.event, &frame.data));
        }
    }
    let conclusion = conclude(&accumulator, truncated);
    let frame = done_frame(&conclusion, &accumulator);
    text.push_str(&encode_frame(&frame.event, &frame.data));
    (text, conclusion)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一段正文增量 + 结束事件。
    ///
    /// 注意：`ProductionMarkerStream` 是**按行**工作的——没有换行的增量会被缓冲，
    /// 直到 `AgentEnded` 触发 flush 才吐出来。测试必须带结束事件，否则断言的是
    /// 「还没到该显示的时候」，而不是「显示错了」。
    fn turn(deltas: &[&str]) -> Vec<PiEvent> {
        let mut events: Vec<PiEvent> = deltas
            .iter()
            .map(|delta| PiEvent::TextDelta(delta.to_string()))
            .collect();
        events.push(PiEvent::AgentEnded);
        events
    }

    #[test]
    fn plain_text_streams_through_untouched() {
        let (frames, conclusion) = run_turn(&turn(&["Hello\n", "world\n"]), "key", false);
        assert!(frames.contains("agent.text_delta"));
        assert!(frames.contains("Hello"));
        assert!(!conclusion.asked_user);
    }

    /// 流式帧里**保留** `<od-done>`，这是上游的明确语义：
    /// 「The live event stream keeps its markers — that is where the chat client
    /// reads the boundary from.」前端靠它读回合边界。
    ///
    /// 该剥的地方是**落库的正文**（`od_verify::done_marker::strip_done_markers`），
    /// 避免复制/导出/旧渲染路径把协议原文给用户看到。这一层还没有消息持久化，
    /// 所以这里只钉住「流里保留」这一半。
    #[test]
    fn stream_keeps_the_done_marker_on_purpose() {
        let (frames, _) = run_turn(&turn(&["Done.\n", "<od-done key=\"abcd\"/>\n"]), "k", false);
        assert!(frames.contains("Done."));
        assert!(
            frames.contains("<od-done"),
            "流里保留标记是刻意的；剥掉它前端就无法判断回合边界"
        );
    }

    #[test]
    fn persisted_body_would_have_markers_stripped() {
        // 落库路径将来要调这个函数；这里直接验证它不会把正文吃坏。
        let body = "Done.\n<od-done key=\"abcd\"/>";
        let stripped = od_verify::done_marker::strip_done_markers(body);
        assert_eq!(stripped.trim(), "Done.");
    }

    #[test]
    fn rejected_command_becomes_an_error_frame() {
        let (frames, _) = run_turn(
            &[PiEvent::Response {
                command: "prompt".to_string(),
                success: false,
                error: Some("boom".to_string()),
            }],
            "k",
            false,
        );
        assert!(frames.contains("agent.error"));
        assert!(frames.contains("boom"));
    }

    #[test]
    fn tools_are_deduplicated_and_usage_is_reported() {
        let (frames, _) = run_turn(
            &[
                PiEvent::ToolUse {
                    name: "read".to_string(),
                },
                PiEvent::ToolUse {
                    name: "read".to_string(),
                },
                PiEvent::Usage {
                    input: 10,
                    output: 2,
                    cache_read: 3,
                },
            ],
            "k",
            false,
        );
        assert_eq!(
            frames.matches("agent.tool_use").count(),
            2,
            "两个事件各一帧"
        );
        assert!(frames.contains("\"cacheRead\":3"));
    }

    #[test]
    fn truncated_stop_reason_marks_the_turn_truncated() {
        let events = [
            PiEvent::TextDelta("cut off mid".to_string()),
            PiEvent::TurnEnded {
                stop_reason: Some("max_tokens".to_string()),
            },
            PiEvent::AgentEnded,
        ];
        let (frames, conclusion) = run_turn(&events, "k", false);
        assert!(conclusion.truncated, "max_tokens 必须判为截断");
        assert!(frames.contains("\"truncated\":true"));
    }

    #[test]
    fn normal_stop_reason_is_not_truncation() {
        let events = [
            PiEvent::TextDelta("done\n".to_string()),
            PiEvent::TurnEnded {
                stop_reason: Some("stop".to_string()),
            },
            PiEvent::AgentEnded,
        ];
        let (_, conclusion) = run_turn(&events, "k", false);
        assert!(!conclusion.truncated);
    }

    #[test]
    fn done_frame_carries_the_conclusion() {
        let (frames, _) = run_turn(&turn(&["hi\n"]), "k", true);
        assert!(frames.contains("agent.done"));
        assert!(frames.contains("\"truncated\":true"));
    }
}
