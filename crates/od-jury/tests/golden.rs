//! 评审解析器的 golden 回归测试。
//!
//! 真值由 `parity/jury-harness.ts` 跑上游真实解析器生成：5 个 canonical
//! transcript × 3 种分块（1 字节 / 7 字节 / 整块）。这里逐事件比对，
//! 包括出错前的部分事件与错误类型。

use std::path::PathBuf;

use od_jury::v1::{ParserOptions, parse};
use serde_json::{Value, json};

/// 数字的 JSON 形式：与上游 `JSON.stringify` 一致，整数值不带小数点。
fn num(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// 仓内 golden：上游输出的一行一个用例。
const GOLDEN: &str = include_str!("../../../parity/jury-cases.jsonl");

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// 按固定长度切块；长度为 0 表示整块。
fn chunk(source: &str, size: usize) -> Vec<String> {
    if size == 0 {
        return vec![source.to_string()];
    }
    let bytes = source.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut start = 0;
    while start < source.len() {
        let mut end = (start + size).min(source.len());
        while end < source.len() && !source.is_char_boundary(end) {
            end += 1;
        }
        out.push(String::from_utf8_lossy(&bytes[start..end]).into_owned());
        start = end;
    }
    out
}

#[test]
fn matches_upstream_on_every_canonical_transcript() {
    let mut cases = 0;
    for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
        let expected: Value = serde_json::from_str(line).expect("golden 行必须是 JSON");
        let fixture = expected["fixture"]
            .as_str()
            .expect("golden 行必须有 fixture");
        let size = expected["chunk"].as_u64().expect("golden 行必须有 chunk") as usize;

        let source = std::fs::read_to_string(fixture_dir().join(fixture))
            .unwrap_or_else(|error| panic!("读取 fixture {fixture} 失败：{error}"));

        let options = ParserOptions {
            run_id: "run-1".to_string(),
            adapter: "fixture".to_string(),
            parser_max_block_bytes: 65_536,
            project_id: "project-1".to_string(),
            artifact_id: "artifact-1".to_string(),
        };
        let outcome = parse(chunk(&source, size), &options);

        let artifacts: Vec<Value> = outcome
            .artifacts
            .iter()
            .map(|artifact| {
                json!({
                    "round": num(artifact.round),
                    "mime": artifact.mime,
                    "body": artifact.body,
                })
            })
            .collect();
        let error = outcome.error.as_ref().map(|error| {
            json!({
                "name": error.kind.name(),
                "message": error.message,
            })
        });
        let actual = json!({
            "fixture": fixture,
            "chunk": size,
            "events": outcome.events,
            "artifacts": artifacts,
            "error": error,
        });

        assert_eq!(
            actual, expected,
            "fixture {fixture} chunk={size} 与上游不一致"
        );
        cases += 1;
    }
    assert!(cases >= 15, "golden 用例过少：{cases}");
}

#[test]
fn chunk_boundaries_do_not_change_the_event_sequence() {
    let source = std::fs::read_to_string(fixture_dir().join("happy-3-rounds.txt"))
        .expect("读取 happy-3-rounds.txt 失败");
    let options = ParserOptions {
        run_id: "run-1".to_string(),
        ..ParserOptions::default()
    };
    let whole = parse(chunk(&source, 0), &options);
    for size in [1usize, 3, 7, 64, 4096] {
        let split = parse(chunk(&source, size), &options);
        assert_eq!(whole.events, split.events, "分块大小 {size} 改变了事件序列");
        assert_eq!(whole.artifacts, split.artifacts);
        assert!(whole.error.is_none() && split.error.is_none());
    }
}

#[test]
fn error_kinds_are_distinguishable() {
    let options = ParserOptions {
        run_id: "run-1".to_string(),
        ..ParserOptions::default()
    };
    for (fixture, expected) in [
        ("malformed-unbalanced.txt", "MalformedBlockError"),
        ("missing-artifact.txt", "MissingArtifactError"),
        ("malformed-oversize.txt", "OversizeBlockError"),
    ] {
        let source = std::fs::read_to_string(fixture_dir().join(fixture))
            .unwrap_or_else(|error| panic!("读取 {fixture} 失败：{error}"));
        let outcome = parse(chunk(&source, 0), &options);
        let error = outcome.error.expect("该 fixture 必须报错");
        assert_eq!(error.kind.name(), expected, "fixture {fixture}");
    }
}
