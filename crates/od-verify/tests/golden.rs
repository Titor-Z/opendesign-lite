//! 验收层 question-form 判定的 golden 回归测试。
//!
//! 真值由 `parity/verify-harness.ts` 跑上游真实函数生成。
//! 注意单位差异：上游闭标签索引是 UTF-16 码元下标，本实现返回 UTF-8 字节偏移，
//! 因此非纯 ASCII 的用例只校验「是否找到」，不校验数值。

use od_verify::question_form::{
    find_question_form_close_tag, has_question_form_open_tag, question_form_body_is_renderable,
};
use serde_json::Value;

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/verify-cases.jsonl");

#[test]
fn matches_upstream_on_every_recorded_predicate() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        match case["fn"].as_str().expect("golden 行必须有 fn") {
            "body" => {
                let body = case["body"].as_str().expect("body 必须是字符串");
                let expected = case["out"].as_bool().expect("out 必须是布尔");
                assert_eq!(
                    question_form_body_is_renderable(body),
                    expected,
                    "正文可渲染性不一致：{body:?}"
                );
            }
            "open" => {
                let sample = case["sample"].as_str().expect("sample 必须是字符串");
                let expected = case["out"].as_bool().expect("out 必须是布尔");
                assert_eq!(
                    has_question_form_open_tag(sample),
                    expected,
                    "开标签识别不一致：{sample:?}"
                );
            }
            "close" => {
                let text = case["text"].as_str().expect("text 必须是字符串");
                let from = case["from"].as_u64().expect("from 必须是数字") as usize;
                let close_tag = case["closeTag"].as_str().expect("closeTag 必须是字符串");
                let expected = case["out"].as_i64().expect("out 必须是数字");
                let actual = find_question_form_close_tag(text, from, close_tag);
                if text.is_ascii() {
                    assert_eq!(actual, expected as isize, "闭标签索引不一致：{text:?}");
                } else {
                    // 单位不同，只比较是否找到。
                    assert_eq!(actual >= 0, expected >= 0, "闭标签是否找到不一致：{text:?}");
                }
            }
            other => panic!("未知用例类型：{other}"),
        }
        cases += 1;
    }
    assert!(cases >= 45, "golden 用例过少：{cases}");
}
