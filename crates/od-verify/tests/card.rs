//! od-card 分段与解析的 golden 回归测试。
//!
//! 真值由 `parity/card-harness.ts` 跑上游真实 `splitOnOdCards` 生成。

use od_verify::od_card::{OdCardSegment, has_od_card, split_on_od_cards};
use serde_json::{Value, json};

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/card-cases.jsonl");

#[test]
fn matches_upstream_on_every_recorded_segment_list() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let name = case["name"].as_str().expect("golden 必须有 name");
        let text = case["text"].as_str().expect("golden 必须有 text");
        let expected = case["segments"].as_array().expect("golden 必须有 segments");

        let actual: Vec<Value> = split_on_od_cards(text)
            .into_iter()
            .map(|segment| match segment {
                OdCardSegment::Text(text) => json!({ "kind": "text", "text": text }),
                OdCardSegment::Card { card, raw } => {
                    json!({ "kind": "card", "card": card, "raw": raw })
                }
            })
            .collect();

        assert_eq!(
            Value::Array(actual),
            Value::Array(expected.clone()),
            "用例 {name}"
        );
        assert_eq!(
            has_od_card(text),
            case["has"].as_bool().expect("golden 必须有 has"),
            "用例 {name} 的 has 不一致"
        );
        cases += 1;
    }
    assert!(cases >= 26, "golden 用例过少：{cases}");
}
