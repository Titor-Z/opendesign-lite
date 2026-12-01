//! 上线棘轮的 golden 回归：真值由 `parity/ratchet-harness.ts` 跑上游真实代码生成。

use od_jury::ratchet::{ConformanceDay, EvaluateParams, RatchetDecision, evaluate_rollout};
use serde_json::Value;

const GOLDEN: &str = include_str!("../../../parity/ratchet-cases.jsonl");

fn as_decision(value: &Value) -> RatchetDecision {
    match value["kind"].as_str().expect("kind") {
        "hold" => RatchetDecision::Hold {
            current: value["current"].as_str().expect("current").to_string(),
            reason: value["reason"].as_str().expect("reason").to_string(),
            passing_days: value["passingDays"].as_u64().expect("passingDays") as u32,
            observed_days: value["observedDays"].as_u64().expect("observedDays") as u32,
        },
        "promote" => RatchetDecision::Promote {
            from: value["from"].as_str().expect("from").to_string(),
            to: value["to"].as_str().expect("to").to_string(),
            evidence_days: value["evidenceDays"].as_u64().expect("evidenceDays") as u32,
        },
        "demote" => RatchetDecision::Demote {
            from: value["from"].as_str().expect("from").to_string(),
            to: value["to"].as_str().expect("to").to_string(),
            reason: value["reason"].as_str().expect("reason").to_string(),
        },
        other => panic!("未知决策种类 {other}"),
    }
}

#[test]
fn ratchet_matches_upstream_on_every_case() {
    let mut count = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let name = case["name"].as_str().expect("name");
        let params = &case["params"];

        let history: Vec<ConformanceDay> = params["history"]
            .as_array()
            .expect("history")
            .iter()
            .map(|row| ConformanceDay {
                date: row["date"].as_str().expect("date").to_string(),
                adapter: row["adapter"].as_str().expect("adapter").to_string(),
                shipped_rate: row["shippedRate"].as_f64().expect("shippedRate"),
                clean_parse_rate: row["cleanParseRate"].as_f64().expect("cleanParseRate"),
                total_runs: row["totalRuns"].as_f64().expect("totalRuns"),
            })
            .collect();

        let evaluate = EvaluateParams {
            current: params["current"].as_str().expect("current").to_string(),
            history,
            window_days: params.get("windowDays").and_then(Value::as_f64),
            shipped_threshold: params.get("shippedThreshold").and_then(Value::as_f64),
            clean_parse_threshold: params.get("cleanParseThreshold").and_then(Value::as_f64),
            now_ms: params["nowMs"].as_i64().expect("nowMs"),
        };

        assert_eq!(
            evaluate_rollout(&evaluate),
            as_decision(&case["out"]),
            "用例 {name} 不一致"
        );
        count += 1;
    }
    assert!(count >= 17, "棘轮用例过少：{count}");
}
