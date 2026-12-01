//! question-form 扫描链与三个验收结论的 golden 回归测试。
//!
//! 真值由 `parity/scan-harness.ts` 跑上游真实代码生成。

use od_verify::chat_protocol::{
    count_renderable_question_forms, emitted_renderable_question_form, scan_question_forms,
};
use od_verify::run_completeness::{
    events_ended_by_asking_user, events_ended_with_unfinished_work, turn_ended_by_asking_user,
};
use serde_json::Value;

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/scan-cases.jsonl");

#[test]
fn matches_upstream_on_every_scan_case() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let name = case["name"].as_str().expect("golden 必须有 name");

        if let Some(text) = case.get("text").and_then(Value::as_str) {
            let scan = scan_question_forms(text);
            assert_eq!(
                scan.renderable as u64,
                case["scan"]["renderable"].as_u64().expect("renderable"),
                "用例 {name} 的可渲染计数不一致"
            );
            assert_eq!(
                scan.unrenderable as u64,
                case["scan"]["unrenderable"].as_u64().expect("unrenderable"),
                "用例 {name} 的不可渲染计数不一致"
            );
            assert_eq!(
                scan.unterminated,
                case["scan"]["unterminated"]
                    .as_bool()
                    .expect("unterminated"),
                "用例 {name} 的未闭合标记不一致"
            );
            assert_eq!(
                count_renderable_question_forms(text) as u64,
                case["count"].as_u64().expect("count"),
                "用例 {name} 的计数不一致"
            );
            assert_eq!(
                emitted_renderable_question_form(text),
                case["emitted"].as_bool().expect("emitted"),
                "用例 {name} 的 emitted 不一致"
            );
            assert_eq!(
                turn_ended_by_asking_user(Some(text)),
                case["turnEnded"].as_bool().expect("turnEnded"),
                "用例 {name} 的 turnEnded 不一致"
            );
        }

        if let Some(events) = case.get("events") {
            assert_eq!(
                events_ended_by_asking_user(Some(events)),
                case["endedByAsking"].as_bool().expect("endedByAsking"),
                "用例 {name} 的 endedByAsking 不一致"
            );
            assert_eq!(
                events_ended_with_unfinished_work(Some(events)),
                case["unfinished"].as_bool().expect("unfinished"),
                "用例 {name} 的 unfinished 不一致"
            );
        }
        cases += 1;
    }
    assert!(cases >= 26, "golden 用例过少：{cases}");
}
