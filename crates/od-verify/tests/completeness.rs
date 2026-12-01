//! 运行完整性判定的 golden 回归测试。
//!
//! 真值由 `parity/completeness-harness.ts` 跑上游真实函数生成。

use od_verify::run_completeness::{
    AuthenticatedDoneCaptureState, advance_authenticated_done_capture,
    events_have_authenticated_done_conclusion, is_todo_write_tool_name, stop_reason_is_truncation,
    strategy_task_proves_delivery, text_has_authenticated_done_conclusion,
    text_has_authenticated_done_marker, todo_items_from_todo_write_input,
    todo_snapshot_has_unfinished_work, todo_status_is_unfinished,
};
use serde_json::Value;

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/completeness-cases.jsonl");

fn optional_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(|text| text.to_string())
}

#[test]
fn matches_upstream_on_every_recorded_predicate() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let function = case["fn"].as_str().expect("golden 行必须有 fn");
        let input = &case["input"];
        let expected = &case["out"];
        match function {
            "stopReason" => {
                assert_eq!(
                    stop_reason_is_truncation(optional_str(input, "stopReason").as_deref()),
                    expected.as_bool().expect("stopReason out"),
                );
            }
            "todoStatus" => {
                assert_eq!(
                    todo_status_is_unfinished(optional_str(input, "status").as_deref()),
                    expected.as_bool().expect("todoStatus out"),
                );
            }
            "doneConclusion" => {
                assert_eq!(
                    text_has_authenticated_done_conclusion(
                        optional_str(input, "text").as_deref(),
                        optional_str(input, "key").as_deref(),
                    ),
                    expected.as_bool().expect("doneConclusion out"),
                    "用例 {}",
                    input["name"]
                );
            }
            "doneMarker" => {
                assert_eq!(
                    text_has_authenticated_done_marker(
                        optional_str(input, "text").as_deref(),
                        optional_str(input, "key").as_deref(),
                    ),
                    expected.as_bool().expect("doneMarker out"),
                    "用例 {}",
                    input["name"]
                );
            }
            "advance" => {
                let key = "5e819e50c013db87";
                let deltas: Vec<String> = input["deltas"]
                    .as_array()
                    .expect("deltas")
                    .iter()
                    .map(|delta| delta.as_str().expect("delta").to_string())
                    .collect();
                let mut state: Option<AuthenticatedDoneCaptureState> = None;
                let mut full = String::new();
                let mut actual: Vec<Value> = Vec::new();
                for delta in &deltas {
                    full.push_str(delta);
                    state = Some(advance_authenticated_done_capture(
                        &full,
                        delta,
                        key,
                        state.as_ref(),
                    ));
                    let current = state.clone().expect("状态必然存在");
                    actual.push(serde_json::json!({
                        "markerTail": current.marker_tail,
                        "awaitingConclusion": current.awaiting_conclusion,
                        "authenticatedConclusion": current.authenticated_conclusion,
                    }));
                }
                assert_eq!(Value::Array(actual), *expected, "用例 {}", input["name"]);
            }
            "todoToolName" => {
                assert_eq!(
                    is_todo_write_tool_name(optional_str(input, "name").as_deref()),
                    expected.as_bool().expect("todoToolName out"),
                );
            }
            "todoSnapshot" => {
                assert_eq!(
                    todo_snapshot_has_unfinished_work(input.get("todos")),
                    expected.as_bool().expect("todoSnapshot out"),
                );
            }
            "todoItems" => {
                let actual =
                    todo_items_from_todo_write_input(input.get("input")).unwrap_or(Value::Null);
                assert_eq!(actual, *expected);
            }
            "provesDelivery" => {
                assert_eq!(
                    strategy_task_proves_delivery(input.get("strategyTask")),
                    expected.as_bool().expect("provesDelivery out"),
                );
            }
            "eventsDone" => {
                assert_eq!(
                    events_have_authenticated_done_conclusion(input.get("events")),
                    expected.as_bool().expect("eventsDone out"),
                    "用例 {}",
                    input["name"]
                );
            }
            other => panic!("未知用例类型：{other}"),
        }
        cases += 1;
    }
    assert!(cases >= 80, "golden 用例过少：{cases}");
}
