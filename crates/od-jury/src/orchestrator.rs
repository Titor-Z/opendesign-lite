//! 评审编排的**纯决策核心**。
//!
//! 上游 `apps/daemon/src/critique/orchestrator.ts`（972 行）把三件事缠在一起：
//! 拉起子进程与解析流、打分与终局判定、写库与广播。这里只搬中间那件——
//! 它决定「这次评审的结论是什么」，也是唯一需要一比一对齐的部分；
//! 子进程与 sqlite 交给 `od-server` 用注入的方式接（见 `rust/MAP.md`）。
//!
//! 输入是解析器已经产出的事件（与上游同一份 JSON 形状），输出是终局状态、
//! 合成分、每轮摘要，以及要广播的 SSE 帧序列。

use serde_json::{Map, Value, json};

use crate::contract::CritiqueConfig;
use crate::scoreboard::{
    COMPOSITE_TOLERANCE, RoundDecision, RoundState, compute_composite, decide_round,
    select_fallback_round,
};

/// 流如何结束。对应上游 try/catch 里的错误分类。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Termination {
    /// 解析自然结束（可能来过 `<SHIP>`，也可能没有）。
    End,
    /// 被取消。
    Aborted,
    /// 超时，附带上游的 `cause`（`per_round_timeout` / `total_timeout`）。
    TimedOut {
        /// 超时种类。
        cause: &'static str,
    },
    /// 子进程非零退出。
    ChildExit {
        /// 退出码。
        code: i32,
    },
    /// 子进程被信号终止（用户取消、被我们杀掉、被系统杀掉）。
    ChildSignaled {
        /// 信号名。
        signal: String,
    },
    /// 解析器判定为退化（块畸形、超限、缺产物）。
    Degraded {
        /// 退化原因。
        reason: &'static str,
    },
    /// 其余内部错误。
    Internal,
}

/// 一条 SSE 帧。
#[derive(Debug, Clone, PartialEq)]
pub struct SseFrame {
    /// 事件名，形如 `critique.ship`。
    pub event: String,
    /// 事件载荷（不含 `type`）。
    pub data: Value,
}

/// 一轮的持久化摘要。
#[derive(Debug, Clone, PartialEq)]
pub struct RoundSummary {
    /// 轮次。
    pub n: u32,
    /// 合成分。
    pub composite: f64,
    /// 必修条数。
    pub must_fix: u32,
    /// 该轮自身的决策。
    pub decision: RoundDecision,
}

/// 编排结果。
#[derive(Debug, Clone, PartialEq)]
pub struct RunOutcome {
    /// 终局状态：`shipped` / `below_threshold` / `failed` / `degraded` /
    /// `interrupted` / `timed_out`。
    pub status: &'static str,
    /// 最终合成分，失败时为 `None`。
    pub composite: Option<f64>,
    /// 每轮摘要。
    pub rounds: Vec<RoundSummary>,
    /// 完整事件流（含补发的规范化 ship / failed / interrupted / degraded）。
    pub events: Vec<Value>,
    /// 要广播的 SSE 帧。
    pub frames: Vec<SseFrame>,
}

/// 上游 `panelEventToSse`：`type` 提到前缀，其余字段进 `data`。
pub fn panel_event_to_sse(event: &Value) -> SseFrame {
    let mut data = Map::new();
    if let Some(record) = event.as_object() {
        for (key, value) in record {
            if key != "type" {
                data.insert(key.clone(), value.clone());
            }
        }
    }
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    SseFrame {
        event: format!("critique.{kind}"),
        data: Value::Object(data),
    }
}

fn field_u32(event: &Value, key: &str) -> u32 {
    event.get(key).and_then(Value::as_u64).unwrap_or(0) as u32
}

fn field_f64(event: &Value, key: &str) -> f64 {
    event.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn field_str<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// 上游 `toFixed(2)`。JS 的舍入是「四舍五入、远离零」，Rust 的 `format!` 也是
/// 就近舍入，但两者在半值上的方向一致（都是远离零），因此可直接用。
fn fixed2(value: f64) -> String {
    format!("{value:.2}")
}

/// 一次评审的状态机。
struct Machine<'a> {
    config: &'a CritiqueConfig,
    run_id: String,
    project_id: String,
    artifact_id: String,
    /// 所有见过的轮次（含未闭合的）。
    rounds: Vec<RoundState>,
    /// 已闭合的轮次，按闭合顺序。
    closed: Vec<RoundState>,
    events: Vec<Value>,
    frames: Vec<SseFrame>,
    /// 扣下的 `<SHIP>`，等 daemon 侧打分后再决定。
    ship: Option<Value>,
}

impl<'a> Machine<'a> {
    fn new(config: &'a CritiqueConfig, run_id: &str, project_id: &str, artifact_id: &str) -> Self {
        Machine {
            config,
            run_id: run_id.to_string(),
            project_id: project_id.to_string(),
            artifact_id: artifact_id.to_string(),
            rounds: Vec::new(),
            closed: Vec::new(),
            events: Vec::new(),
            frames: Vec::new(),
            ship: None,
        }
    }

    /// 推一个事件并广播。
    fn emit(&mut self, event: Value) {
        self.frames.push(panel_event_to_sse(&event));
        self.events.push(event);
    }

    /// 上游 `emitParserWarning`：编排器自己产生的告警。
    fn emit_warning(&mut self, kind: &str) {
        let event = json!({
            "type": "parser_warning",
            "runId": self.run_id,
            "kind": kind,
            "position": 0,
        });
        self.emit(event);
    }

    /// 取（必要时创建）某一轮的状态。
    fn round_mut(&mut self, n: u32) -> &mut RoundState {
        if let Some(index) = self.rounds.iter().position(|round| round.n == n) {
            return &mut self.rounds[index];
        }
        self.rounds.push(RoundState::new(n));
        self.rounds.last_mut().expect("刚压入的元素必然存在")
    }

    /// 折一个事件进来。`ship` 只扣下、不广播。
    fn absorb(&mut self, event: Value) {
        let kind = field_str(&event, "type").to_string();
        if kind == "ship" {
            self.ship = Some(event);
            return;
        }
        self.emit(event.clone());

        match kind.as_str() {
            "panelist_open" => {
                let n = field_u32(&event, "round");
                self.round_mut(n);
            }
            "panelist_close" => {
                let n = field_u32(&event, "round");
                let role = field_str(&event, "role").to_string();
                let score = field_f64(&event, "score");
                let weights = self.config.weights;
                let round = self.round_mut(n);
                round.scores.set(&role, score);
                round.composite = compute_composite(&round.scores, &weights);
            }
            "panelist_must_fix" => {
                let n = field_u32(&event, "round");
                self.round_mut(n).must_fix += 1;
            }
            "round_end" => {
                let n = field_u32(&event, "round");
                let reported = field_f64(&event, "composite");
                let reported_must_fix = field_u32(&event, "mustFix");
                let Some(round) = self.rounds.iter().find(|round| round.n == n).copied() else {
                    return;
                };
                // daemon 侧算出来的值才是权威；模型自报值只作参考。
                if (reported - round.composite).abs() > COMPOSITE_TOLERANCE
                    || reported_must_fix != round.must_fix
                {
                    self.emit_warning("composite_mismatch");
                }
                self.closed.push(round);
            }
            _ => {}
        }
    }

    /// 补一条 `<SHIP>` 的规范化版本（状态与合成分以 daemon 为准）。
    fn emit_ship(&mut self, round: &RoundState, status: &str, summary: String) {
        let event = json!({
            "type": "ship",
            "runId": self.run_id,
            "round": round.n,
            "composite": round.composite,
            "status": status,
            "artifactRef": {
                "projectId": self.project_id,
                "artifactId": self.artifact_id,
            },
            "summary": summary,
        });
        self.emit(event);
    }

    fn summaries(&self) -> Vec<RoundSummary> {
        let config = self.config;
        self.closed
            .iter()
            .map(|round| RoundSummary {
                n: round.n,
                composite: round.composite,
                must_fix: round.must_fix,
                decision: decide_round(round.composite, round.must_fix, config),
            })
            .collect()
    }

    /// 正常收尾：有 `<SHIP>` 就走 daemon 打分，没有就按兜底策略。
    fn finish(&mut self) -> (&'static str, Option<f64>) {
        // 模型声明的 `<SHIP>` 指向一个 daemon 从未闭合的轮次时不可信：
        // 丢掉它、记告警，落到兜底路径。
        if let Some(ship) = self.ship.clone() {
            let n = field_u32(&ship, "round");
            if !self.closed.iter().any(|round| round.n == n) {
                self.emit_warning("duplicate_ship");
                self.ship = None;
            }
        }

        if let Some(ship) = self.ship.clone() {
            let n = field_u32(&ship, "round");
            let round = self
                .closed
                .iter()
                .find(|round| round.n == n)
                .copied()
                .expect("上面已确认该轮存在");
            if (field_f64(&ship, "composite") - round.composite).abs() > COMPOSITE_TOLERANCE {
                self.emit_warning("composite_mismatch");
            }
            let decision = decide_round(round.composite, round.must_fix, self.config);
            let status = if decision == RoundDecision::Ship {
                "shipped"
            } else {
                "below_threshold"
            };
            let summary = field_str(&ship, "summary").to_string();
            self.emit_ship(&round, status, summary);
            return (status, Some(round.composite));
        }

        // 没有 `<SHIP>`（或它的 SHIP 被判不可信）：按兜底策略收尾。
        match select_fallback_round(&self.closed, self.config.fallback_policy) {
            Some(round) => {
                let summary = format!(
                    "Fallback: best round {} composite {}",
                    round.n,
                    fixed2(round.composite)
                );
                self.emit_ship(&round, "below_threshold", summary);
                ("below_threshold", Some(round.composite))
            }
            None => {
                let event = json!({
                    "type": "failed",
                    "runId": self.run_id,
                    "cause": "orchestrator_internal",
                });
                self.emit(event);
                ("failed", None)
            }
        }
    }

    /// 被取消或被信号杀掉：能把已完成的最好一轮带走就带走。
    fn finish_interrupted(&mut self, reason: &str) -> (&'static str, Option<f64>) {
        let fallback = select_fallback_round(&self.closed, self.config.fallback_policy);
        let mut composite = None;
        if let Some(round) = fallback {
            composite = Some(round.composite);
            let summary = match reason {
                "" => format!(
                    "Interrupted after round {}, best composite {}",
                    round.n,
                    fixed2(round.composite)
                ),
                other => format!(
                    "Child terminated by signal {other} after round {}, best composite {}",
                    round.n,
                    fixed2(round.composite)
                ),
            };
            self.emit_ship(&round, "interrupted", summary);
        }
        let best_round = self.closed.last().map(|round| round.n).unwrap_or(0);
        let event = json!({
            "type": "interrupted",
            "runId": self.run_id,
            "bestRound": best_round,
            "composite": composite.unwrap_or(0.0),
        });
        self.emit(event);
        ("interrupted", composite)
    }

    /// 超时：与取消同样先带走最好一轮，再补 `failed` 说明超时种类。
    fn finish_timed_out(&mut self, cause: &str) -> (&'static str, Option<f64>) {
        let fallback = select_fallback_round(&self.closed, self.config.fallback_policy);
        let mut composite = None;
        if let Some(round) = fallback {
            composite = Some(round.composite);
            let summary = format!(
                "Timed out after round {}, best composite {}",
                round.n,
                fixed2(round.composite)
            );
            self.emit_ship(&round, "timed_out", summary);
        }
        let event = json!({
            "type": "failed",
            "runId": self.run_id,
            "cause": cause,
        });
        self.emit(event);
        ("timed_out", composite)
    }

    fn finish_failed(&mut self, cause: &str) -> (&'static str, Option<f64>) {
        let event = json!({
            "type": "failed",
            "runId": self.run_id,
            "cause": cause,
        });
        self.emit(event);
        ("failed", None)
    }

    fn finish_degraded(&mut self, reason: &str) -> (&'static str, Option<f64>) {
        let adapter = self
            .events
            .iter()
            .find(|event| field_str(event, "type") == "run_started")
            .map(|event| field_str(event, "adapter").to_string())
            .unwrap_or_default();
        let event = json!({
            "type": "degraded",
            "runId": self.run_id,
            "reason": reason,
            "adapter": adapter,
        });
        self.emit(event);
        ("degraded", None)
    }

    /// 按终止方式收尾。
    fn resolve(&mut self, termination: &Termination) -> (&'static str, Option<f64>) {
        match termination {
            Termination::End => self.finish(),
            Termination::Aborted => self.finish_interrupted(""),
            Termination::ChildSignaled { signal } => self.finish_interrupted(signal),
            Termination::TimedOut { cause } => self.finish_timed_out(cause),
            Termination::ChildExit { .. } => self.finish_failed("cli_exit_nonzero"),
            Termination::Degraded { reason } => self.finish_degraded(reason),
            Termination::Internal => self.finish_failed("orchestrator_internal"),
        }
    }
}

/// 跑一次评审的决策核心。
///
/// * `events`：解析器按顺序产出的事件（与上游同一份 JSON 形状）。
/// * `termination`：流是怎么结束的。
pub fn run(
    events: impl IntoIterator<Item = Value>,
    termination: Termination,
    config: &CritiqueConfig,
    run_id: &str,
    project_id: &str,
    artifact_id: &str,
) -> RunOutcome {
    let mut machine = Machine::new(config, run_id, project_id, artifact_id);
    for event in events {
        machine.absorb(event);
    }
    let (status, composite) = machine.resolve(&termination);
    let rounds = machine.summaries();
    RunOutcome {
        status,
        composite,
        rounds,
        events: machine.events,
        frames: machine.frames,
    }
}

/// 上游 `toFixed(2)` 的格式化结果，供调用方拼摘要。
pub fn format_composite(value: f64) -> String {
    fixed2(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::default_critique_config;

    fn open(round: u32, role: &str) -> Value {
        json!({"type": "panelist_open", "runId": "r1", "round": round, "role": role})
    }

    fn close(round: u32, role: &str, score: f64) -> Value {
        json!({"type": "panelist_close", "runId": "r1", "round": round, "role": role, "score": score})
    }

    fn round_end(round: u32, composite: f64, must_fix: u32) -> Value {
        json!({
            "type": "round_end", "runId": "r1", "round": round,
            "composite": composite, "mustFix": must_fix,
            "decision": "continue", "reason": "",
        })
    }

    fn run_all(events: Vec<Value>, termination: Termination) -> RunOutcome {
        let config = default_critique_config();
        run(events, termination, &config, "r1", "p1", "a1")
    }

    #[test]
    fn ship_above_threshold_is_shipped() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 9.0),
                round_end(1, 9.0, 0),
                json!({"type": "ship", "runId": "r1", "round": 1, "composite": 9.0, "status": "shipped", "summary": "ok"}),
            ],
            Termination::End,
        );
        assert_eq!(outcome.status, "shipped");
        assert_eq!(outcome.composite, Some(9.0));
        assert_eq!(outcome.rounds.len(), 1);
        assert_eq!(outcome.rounds[0].decision, RoundDecision::Ship);
    }

    #[test]
    fn ship_with_must_fix_is_below_threshold() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 9.5),
                json!({"type": "panelist_must_fix", "runId": "r1", "round": 1, "role": "critic", "text": "x"}),
                round_end(1, 9.5, 1),
                json!({"type": "ship", "runId": "r1", "round": 1, "composite": 9.5, "status": "shipped", "summary": "ok"}),
            ],
            Termination::End,
        );
        assert_eq!(outcome.status, "below_threshold");
    }

    #[test]
    fn ship_for_unclosed_round_falls_back() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 7.0),
                round_end(1, 7.0, 0),
                json!({"type": "ship", "runId": "r1", "round": 2, "composite": 9.0, "status": "shipped", "summary": "ok"}),
            ],
            Termination::End,
        );
        // SHIP 不可信 → duplicate_ship 告警 → 兜底 ship_best 取第 1 轮。
        assert_eq!(outcome.status, "below_threshold");
        assert_eq!(outcome.composite, Some(7.0));
        assert!(outcome.events.iter().any(|event| {
            field_str(event, "type") == "parser_warning"
                && field_str(event, "kind") == "duplicate_ship"
        }));
    }

    #[test]
    fn composite_mismatch_is_flagged_but_daemon_wins() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 8.0),
                round_end(1, 9.9, 0),
            ],
            Termination::End,
        );
        assert!(outcome.events.iter().any(|event| {
            field_str(event, "type") == "parser_warning"
                && field_str(event, "kind") == "composite_mismatch"
        }));
        // 持久化的是 daemon 算出来的 8.0，不是模型自报的 9.9。
        assert_eq!(outcome.rounds[0].composite, 8.0);
    }

    #[test]
    fn abort_ships_best_so_far() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 8.5),
                round_end(1, 8.5, 0),
            ],
            Termination::Aborted,
        );
        assert_eq!(outcome.status, "interrupted");
        assert_eq!(outcome.composite, Some(8.5));
        let interrupted = outcome
            .events
            .iter()
            .find(|event| field_str(event, "type") == "interrupted")
            .expect("必须补一条 interrupted");
        assert_eq!(interrupted["bestRound"], 1);
    }

    #[test]
    fn timeout_then_failed() {
        let outcome = run_all(
            vec![
                open(1, "critic"),
                close(1, "critic", 6.0),
                round_end(1, 6.0, 0),
            ],
            Termination::TimedOut {
                cause: "per_round_timeout",
            },
        );
        assert_eq!(outcome.status, "timed_out");
        let last = outcome.events.last().expect("至少有一条事件");
        assert_eq!(field_str(last, "type"), "failed");
        assert_eq!(field_str(last, "cause"), "per_round_timeout");
    }

    #[test]
    fn failure_without_rounds_has_no_composite() {
        let outcome = run_all(vec![], Termination::ChildExit { code: 2 });
        assert_eq!(outcome.status, "failed");
        assert_eq!(outcome.composite, None);
        assert!(outcome.rounds.is_empty());
    }

    #[test]
    fn sse_frames_strip_the_type_field() {
        let outcome = run_all(vec![open(1, "critic")], Termination::End);
        assert_eq!(outcome.frames[0].event, "critique.panelist_open");
        assert!(outcome.frames[0].data.get("type").is_none());
        assert_eq!(outcome.frames[0].data["round"], 1);
    }
}
