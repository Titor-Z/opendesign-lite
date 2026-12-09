//! 运行（run）：`POST /api/runs` + `GET /api/runs/:id/events`。
//!
//! **这是前端真正的发消息链路**。它不是"POST 消息、响应里带流"，而是：
//! 1. `POST /api/runs` 建一轮运行，返回 run id；
//! 2. 客户端再去 `GET /api/runs/:id/events` 订阅 SSE，事件名依次是
//!    `start` → 若干 `agent` → `end`（可选 `error`）。
//!
//! 一条 `agent` 事件的 `data` 形如 `{"type":"text_delta","delta":"…"}`——
//! 前端按 `type` 分派（见 `providers/daemon.ts` 的 `translateAgentEvent`）。
//!
//! 之前我实现的是 `POST /api/projects/:id/conversations/:cid/messages` 直接回 SSE，
//! 那条路径前端**根本没用**，所以界面上每一轮都是失败（红点 + 重试）。

use std::collections::HashMap;
use std::sync::Mutex;

use od_agent::pi_events::PiEvent;
use od_flow::marker_stream::ProductionMarkerStream;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

/// 一轮运行的状态。
pub struct RunHandle {
    /// 事件接收端的生产者；`None` 表示这轮已结束。
    pub sender: Option<UnboundedSender<RunFrame>>,
    /// 结束后可供迟到订阅者回放的事件。
    pub history: Vec<RunFrame>,
    /// 轮次是否已结束。
    pub finished: bool,
    /// 所属项目（`GET /api/runs/:id` 要回这个字段）。
    pub project_id: String,
    /// 创建时间（毫秒）。
    pub created_at: i64,
    /// 最近变动时间（毫秒）。
    pub updated_at: i64,
}

/// 一条 SSE 帧（事件名 + JSON 载荷）。
#[derive(Debug, Clone)]
pub struct RunFrame {
    /// 事件名：`start` / `agent` / `error` / `end`。
    pub event: &'static str,
    /// 载荷。
    pub data: Value,
}

/// 运行注册表。
#[derive(Default)]
pub struct RunRegistry {
    runs: Mutex<HashMap<String, RunHandle>>,
    /// run → project 索引：删除项目时要先取消该项目的运行
    /// （上游 `cancelRunsOwnedBy`，防子进程孤儿继续计费写已删目录）。
    project_of: Mutex<HashMap<String, String>>,
    /// run → conversation 索引（`GET /api/runs/:id` 要回 `conversationId`）。
    conversation_of: Mutex<HashMap<String, String>>,
}

impl RunRegistry {
    /// 登记一轮运行，返回接收端（给 SSE 订阅者）与可写端（给执行线程）。
    pub fn register(
        &self,
        run_id: &str,
        project_id: &str,
        conversation_id: Option<&str>,
    ) -> Option<tokio::sync::mpsc::UnboundedReceiver<RunFrame>> {
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        let now = now_millis();
        {
            let mut runs = self.runs.lock().expect("运行表被毒化");
            runs.insert(
                run_id.to_string(),
                RunHandle {
                    sender: Some(sender),
                    history: Vec::new(),
                    finished: false,
                    project_id: project_id.to_string(),
                    created_at: now,
                    updated_at: now,
                },
            );
        }
        self.project_of
            .lock()
            .expect("运行表被毒化")
            .insert(run_id.to_string(), project_id.to_string());
        if let Some(conversation_id) = conversation_id {
            self.conversation_of
                .lock()
                .expect("运行表被毒化")
                .insert(run_id.to_string(), conversation_id.to_string());
        }
        Some(receiver)
    }

    /// `GET /api/runs/:id` 的状态体（上游 `statusBody` 的最小子集）。
    ///
    /// 未知 run 返回 `None`（调用方回 404）。我们的 run 只活在内存里，
    /// 服务重启后连不上是事实，与上游「运行记录已清理」的语义一致。
    pub fn status_body(&self, run_id: &str) -> Option<serde_json::Value> {
        let runs = self.runs.lock().expect("运行表被毒化");
        let handle = runs.get(run_id)?;
        let conversation_id = self
            .conversation_of
            .lock()
            .expect("运行表被毒化")
            .get(run_id)
            .cloned();
        Some(json!({
            "id": run_id,
            "projectId": handle.project_id,
            "conversationId": conversation_id,
            "agentId": "pi",
            "status": if handle.finished { "succeeded" } else { "running" },
            "createdAt": handle.created_at,
            "updatedAt": handle.updated_at,
            "cancelRequested": false,
            "cancelOrigin": serde_json::Value::Null,
            "exitCode": if handle.finished { json!(0) } else { serde_json::Value::Null },
            "signal": serde_json::Value::Null,
            "error": serde_json::Value::Null,
            "errorCode": serde_json::Value::Null,
            "childExited": handle.finished,
        }))
    }

    /// 推进一帧：既记入历史，也发给订阅者。
    pub fn push(&self, run_id: &str, frame: RunFrame) {
        let mut runs = self.runs.lock().expect("运行表被毒化");
        let Some(handle) = runs.get_mut(run_id) else {
            return;
        };
        if let Some(sender) = handle.sender.as_ref()
            && sender.send(frame.clone()).is_err()
        {
            // 订阅者已断开：只记历史，不再投递。
            handle.sender = None;
        }
        handle.history.push(frame);
        handle.updated_at = now_millis();
    }

    /// 标记结束。
    pub fn finish(&self, run_id: &str) {
        let mut runs = self.runs.lock().expect("运行表被毒化");
        if let Some(handle) = runs.get_mut(run_id) {
            handle.finished = true;
            handle.sender = None;
            handle.updated_at = now_millis();
        }
    }

    /// 取历史（本轮已结束时用于补发）。
    pub fn history(&self, run_id: &str) -> Option<Vec<RunFrame>> {
        let runs = self.runs.lock().expect("运行表被毒化");
        runs.get(run_id).map(|handle| handle.history.clone())
    }

    /// 这轮是否已结束。
    pub fn finished(&self, run_id: &str) -> bool {
        let runs = self.runs.lock().expect("运行表被毒化");
        runs.get(run_id)
            .map(|handle| handle.finished)
            .unwrap_or(true)
    }

    /// 丢弃一轮（取消或收尾后）。
    pub fn forget(&self, run_id: &str) {
        let mut runs = self.runs.lock().expect("运行表被毒化");
        runs.remove(run_id);
        self.project_of.lock().expect("运行表被毒化").remove(run_id);
    }

    /// 取消某项目下的全部运行：补一条 `end(canceled)` 帧并注销。
    ///
    /// 与上游 `cancelRunsOwnedBy` 的差别：上游还会杀掉 CLI 子进程；
    /// 我们这边的阻塞任务在子进程自然结束后自行退出，继续产生的帧因
    /// 注册表已注销而被丢弃。已在 `rust/REPLAY.md` 登记该差异。
    pub fn cancel_for_project(&self, project_id: &str) {
        // 收集要取消的 run id，避免持两把锁交叉。
        let doomed: Vec<String> = {
            let index = self.project_of.lock().expect("运行表被毒化");
            index
                .iter()
                .filter(|(_, owner)| owner.as_str() == project_id)
                .map(|(run_id, _)| run_id.clone())
                .collect()
        };
        if doomed.is_empty() {
            return;
        }
        {
            let mut runs = self.runs.lock().expect("运行表被毒化");
            for run_id in &doomed {
                if let Some(handle) = runs.get_mut(run_id) {
                    handle.finished = true;
                    handle.sender = None;
                    handle.history.push(RunFrame {
                        event: "end",
                        data: json!({
                            "code": 0,
                            "signal": serde_json::Value::Null,
                            "status": "canceled",
                        }),
                    });
                }
            }
        }
        let mut index = self.project_of.lock().expect("运行表被毒化");
        for run_id in &doomed {
            index.remove(run_id);
        }
        let mut runs = self.runs.lock().expect("运行表被毒化");
        for run_id in &doomed {
            runs.remove(run_id);
        }
    }
}

/// 当前毫秒时间戳。
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 把 `PiEvent` 翻成前端认识的 `agent` 载荷；返回 `None` 表示不转发。
pub fn agent_payload(
    event: &PiEvent,
    stream: &mut ProductionMarkerStream,
    text: &mut String,
) -> Option<Value> {
    match event {
        PiEvent::TextDelta(delta) => {
            let visible = stream.push(delta, false, true);
            text.push_str(&visible);
            (!visible.is_empty()).then(|| json!({ "type": "text_delta", "delta": visible }))
        }
        PiEvent::ThinkingDelta(delta) => Some(json!({ "type": "thinking_delta", "delta": delta })),
        PiEvent::ToolUse { name } => Some(json!({ "type": "tool_use", "name": name })),
        PiEvent::Usage {
            input,
            output,
            cache_read,
        } => Some(json!({
            "type": "usage",
            "usage": {
                "input_tokens": input,
                "output_tokens": output,
                "cached_read_tokens": cache_read,
            }
        })),
        PiEvent::TurnStarted => Some(json!({ "type": "status", "label": "thinking" })),
        PiEvent::AgentStarted => Some(json!({ "type": "status", "label": "working" })),
        PiEvent::Response { success, error, .. } => (!*success).then(|| {
            json!({
                "type": "error",
                "message": error.clone().unwrap_or_else(|| "agent rejected the command".to_string()),
            })
        }),
        PiEvent::AgentEnded => {
            let tail = stream.push("", true, true);
            text.push_str(&tail);
            (!tail.is_empty()).then(|| json!({ "type": "text_delta", "delta": tail }))
        }
        PiEvent::TurnEnded { .. } | PiEvent::ExtensionUi { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_stores_history_and_marks_finished() {
        let registry = RunRegistry::default();
        let _receiver = registry.register("r1", "p1", Some("c1")).expect("登记");
        registry.push(
            "r1",
            RunFrame {
                event: "start",
                data: json!({ "bin": "pi" }),
            },
        );
        registry.finish("r1");
        assert!(registry.finished("r1"));
        let history = registry.history("r1").expect("历史");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].event, "start");
    }

    #[test]
    fn text_delta_payload_matches_client_shape() {
        let mut stream = ProductionMarkerStream::new("k");
        let mut text = String::new();
        let payload = agent_payload(
            &PiEvent::TextDelta("hi\n".to_string()),
            &mut stream,
            &mut text,
        )
        .expect("应当转发");
        assert_eq!(payload["type"], "text_delta");
        assert_eq!(payload["delta"], "hi\n");
    }

    #[test]
    fn usage_is_renamed_to_token_fields_the_client_reads() {
        let mut stream = ProductionMarkerStream::new("k");
        let mut text = String::new();
        let payload = agent_payload(
            &PiEvent::Usage {
                input: 10,
                output: 2,
                cache_read: 3,
            },
            &mut stream,
            &mut text,
        )
        .expect("应当转发");
        assert_eq!(payload["usage"]["input_tokens"], 10);
        assert_eq!(payload["usage"]["cached_read_tokens"], 3);
    }

    #[test]
    fn rejected_command_becomes_error_payload() {
        let mut stream = ProductionMarkerStream::new("k");
        let mut text = String::new();
        let payload = agent_payload(
            &PiEvent::Response {
                command: "prompt".to_string(),
                success: false,
                error: Some("boom".to_string()),
            },
            &mut stream,
            &mut text,
        )
        .expect("应当转发");
        assert_eq!(payload["type"], "error");
        assert_eq!(payload["message"], "boom");
    }

    #[test]
    fn unknown_run_reports_finished_and_no_history() {
        let registry = RunRegistry::default();
        assert!(registry.finished("nope"));
        assert!(registry.history("nope").is_none());
    }

    #[test]
    fn cancel_for_project_finishes_only_its_runs() {
        let registry = RunRegistry::default();
        let _r1 = registry
            .register("r1", "p1", Some("c1"))
            .expect("登记 p1 的运行");
        let _r2 = registry
            .register("r2", "p2", Some("c2"))
            .expect("登记 p2 的运行");
        registry.push(
            "r1",
            RunFrame {
                event: "start",
                data: json!({ "bin": "pi" }),
            },
        );
        registry.push(
            "r2",
            RunFrame {
                event: "start",
                data: json!({ "bin": "pi" }),
            },
        );
        registry.cancel_for_project("p1");
        // p1 的运行被整体注销（订阅者收到 end(canceled) 后不再可回放）；
        // p2 的不受影响。
        assert!(registry.history("r1").is_none());
        assert!(registry.finished("r1"));
        assert!(!registry.finished("r2"));
        let history = registry.history("r2").expect("p2 历史还在");
        assert_eq!(history.len(), 1);
    }
}
