//! 调度层流式前端的 golden 回归测试。
//!
//! 真值由 `parity/flow-harness.ts` 跑上游 `createOdNextRunProtocol` 生成：
//! 14 段文本 × 3 种分块。逐增量比对可见文本，并比对最终结论与可见全量。

use od_flow::protocol::OdNextRunProtocol;
use serde_json::Value;

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/flow-cases.jsonl");

/// 按固定长度切块；长度为 0 表示整块。
fn chunk(source: &str, size: usize) -> Vec<String> {
    if size == 0 {
        return vec![source.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut start = 0usize;
    while start < source.len() {
        let mut end = (start + size).min(source.len());
        while end < source.len() && !source.is_char_boundary(end) {
            end += 1;
        }
        out.push(source[start..end].to_string());
        start = end;
    }
    out
}

/// golden 里的文本表，与 `parity/flow-harness.ts` 的 `TEXTS` 一一对应。
fn text_for(name: &str) -> String {
    const KEY: &str = "5e819e50c013db87";
    match name {
        "plain" => "Plan: ship one page.\n".to_string(),
        "exact" => format!("Plan: ship one page.\n<od-production-ready key=\"{KEY}\" />"),
        "glued" => format!("Plan: ship one page.<od-production-ready key=\"{KEY}\" />"),
        "noSlash" => format!("Plan: ship one page.\n<od-production-ready key=\"{KEY}\">"),
        "bare" => format!("Plan: ship one page.\nod-production-ready key=\"{KEY}\""),
        "wrongKey" => {
            "Plan: ship one page.\n<od-production-ready key=\"0000000000000000\" />".to_string()
        }
        "fenced" => {
            format!("Plan: ship one page.\n```\n<od-production-ready key=\"{KEY}\" />\n```\n")
        }
        "inlineCode" => format!("Plan: ship one page.\n`<od-production-ready key=\"{KEY}\" />`\n"),
        "notFinal" => {
            format!("Plan.\n<od-production-ready key=\"{KEY}\" />\nMore prose after the marker.\n")
        }
        "emptyPlan" => format!("<od-production-ready key=\"{KEY}\" />"),
        "legacyBlock" => format!(
            "Plan: ship one page.\n<open-design-runtime-state version=\"1\">{{\"a\":1}}</open-design-runtime-state>\n<od-production-ready key=\"{KEY}\" />"
        ),
        "legacyUnclosed" => "Plan.\n<open-design-plan-contract>{\"x\":2}".to_string(),
        "tagSplitAcrossChunks" => {
            format!("Plan: ship one page.\n<od-production-ready key=\"{KEY}\" />")
        }
        "crlf" => format!("Plan: ship one page.\r\n<od-production-ready key=\"{KEY}\" />\r\n"),
        other => panic!("golden 里出现未知文本名：{other}"),
    }
}

#[test]
fn matches_upstream_on_every_recorded_stream() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let expected: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let name = expected["name"].as_str().expect("golden 行必须有 name");
        let size = expected["chunk"].as_u64().expect("golden 行必须有 chunk") as usize;
        let source = text_for(name);

        let mut protocol = OdNextRunProtocol::new("5e819e50c013db87");
        let mut deltas: Vec<String> = Vec::new();
        for piece in chunk(&source, size) {
            deltas.push(protocol.push(&piece, true));
        }
        let (reply, visible_tail) = protocol.finish();

        let expected_deltas: Vec<String> = expected["deltas"]
            .as_array()
            .expect("golden 必须有 deltas")
            .iter()
            .map(|value| value.as_str().expect("delta 必须是字符串").to_string())
            .collect();
        assert_eq!(
            deltas, expected_deltas,
            "文本 {name} 分块 {size} 的增量不一致"
        );
        assert_eq!(
            visible_tail,
            expected["visibleTail"].as_str().expect("visibleTail"),
            "文本 {name} 分块 {size} 的末尾增量不一致"
        );
        assert_eq!(
            reply.visible_text,
            expected["parsed"]["visibleText"]
                .as_str()
                .expect("visibleText"),
            "文本 {name} 分块 {size} 的可见全量不一致"
        );
        assert_eq!(
            reply.production_ready,
            expected["parsed"]["productionReady"]
                .as_bool()
                .expect("productionReady"),
            "文本 {name} 分块 {size} 的结论不一致"
        );
        cases += 1;
    }
    assert!(cases >= 42, "golden 用例过少：{cases}");
}
