//! 评分链与契约层的 golden 回归：真值由上游真实代码生成。
//!
//! - `parity/scoreboard-harness.ts` → `scoreboard-cases.jsonl`
//! - `parity/contract-harness.ts` → `contract-cases.jsonl`

use od_jury::contract::{
    CRITIQUE_BLOCK_TAGS, CRITIQUE_INLINE_TAGS, CRITIQUE_PROTOCOL_VERSION, CritiqueConfig,
    DEGRADED_REASONS, FAILED_CAUSES, FALLBACK_POLICIES, PANELIST_ROLES, PARSER_WARNING_KINDS,
    ROUND_DECISIONS, SHIP_STATUSES, default_critique_config, strip_critique_grammar,
    validate_config,
};
use od_jury::scoreboard::{RoundState, compute_composite, decide_round, select_fallback_round};
use serde_json::Value;

/// 上游评分链的输出。
const SCOREBOARD: &str = include_str!("../../../parity/scoreboard-cases.jsonl");
/// 上游契约层的输出。
const CONTRACT: &str = include_str!("../../../parity/contract-cases.jsonl");

fn cases(raw: &str) -> impl Iterator<Item = Value> + '_ {
    raw.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("golden 行必须是 JSON"))
}

fn names(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("必须是数组")
        .iter()
        .map(|item| item.as_str().expect("必须都是字符串").to_string())
        .collect()
}

#[test]
fn composite_matches_upstream() {
    let config = default_critique_config();
    let mut count = 0;
    for case in cases(SCOREBOARD) {
        if case["fn"].as_str() != Some("composite") {
            continue;
        }
        let name = case["name"].as_str().expect("name");
        let mut scores = od_jury::scoreboard::RoleScores::default();
        for (role, score) in case["scores"].as_object().expect("scores") {
            scores.set(role, score.as_f64().expect("分数是数字"));
        }
        let expected = case["out"].as_f64().expect("out");
        let actual = compute_composite(&scores, &config.weights);
        assert!(
            (actual - expected).abs() < 1e-9,
            "用例 {name}：上游 {expected}，本地 {actual}"
        );
        count += 1;
    }
    assert!(count >= 8, "合成分用例过少：{count}");
}

#[test]
fn round_decision_matches_upstream() {
    let config = default_critique_config();
    let mut count = 0;
    for case in cases(SCOREBOARD) {
        if case["fn"].as_str() != Some("decide") {
            continue;
        }
        let composite = case["composite"].as_f64().expect("composite");
        let must_fix = case["mustFix"].as_u64().expect("mustFix") as u32;
        let expected = case["out"].as_str().expect("out");
        assert_eq!(
            decide_round(composite, must_fix, &config).as_str(),
            expected,
            "用例 composite={composite} mustFix={must_fix}"
        );
        count += 1;
    }
    assert!(count >= 6, "决策用例过少：{count}");
}

#[test]
fn fallback_selection_matches_upstream() {
    let mut count = 0;
    for case in cases(SCOREBOARD) {
        if case["fn"].as_str() != Some("fallback") {
            continue;
        }
        let name = case["name"].as_str().expect("name");
        let policy = case["policy"].as_str().expect("policy");
        let rounds: Vec<RoundState> = case["rounds"]
            .as_array()
            .expect("rounds")
            .iter()
            .map(|pair| {
                let n = pair[0].as_u64().expect("n") as u32;
                let mut round = RoundState::new(n);
                round.composite = pair[1].as_f64().expect("composite");
                round
            })
            .collect();
        let expected = case["out"].as_u64().map(|value| value as u32);
        let actual = select_fallback_round(&rounds, policy).map(|round| round.n);
        assert_eq!(actual, expected, "用例 {name} 策略 {policy}");
        count += 1;
    }
    assert!(count >= 18, "兜底用例过少：{count}");
}

#[test]
fn config_defaults_match_upstream() {
    let mut checked = false;
    for case in cases(CONTRACT) {
        match case["fn"].as_str() {
            Some("defaults") => {
                let upstream = &case["out"];
                let config = default_critique_config();
                assert_eq!(config.cast, names(&upstream["cast"]));
                assert_eq!(
                    config.enabled,
                    upstream["enabled"].as_bool().expect("enabled")
                );
                assert_eq!(
                    config.max_rounds,
                    upstream["maxRounds"].as_u64().expect("maxRounds") as u32
                );
                assert_eq!(
                    config.score_scale,
                    upstream["scoreScale"].as_u64().expect("scoreScale") as u32
                );
                assert_eq!(
                    config.score_threshold,
                    upstream["scoreThreshold"].as_f64().expect("scoreThreshold")
                );
                assert_eq!(
                    config.per_round_timeout_ms,
                    upstream["perRoundTimeoutMs"].as_u64().expect("perRound")
                );
                assert_eq!(
                    config.total_timeout_ms,
                    upstream["totalTimeoutMs"].as_u64().expect("total")
                );
                assert_eq!(
                    config.parser_max_block_bytes,
                    upstream["parserMaxBlockBytes"].as_u64().expect("block") as usize
                );
                assert_eq!(
                    config.fallback_policy,
                    upstream["fallbackPolicy"].as_str().expect("policy")
                );
                assert_eq!(
                    config.protocol_version,
                    upstream["protocolVersion"].as_u64().expect("version") as u32
                );
                assert_eq!(
                    config.max_concurrent_runs,
                    upstream["maxConcurrentRuns"].as_u64().expect("concurrent") as u32
                );
                let weights = &upstream["weights"];
                assert_eq!(
                    config.weights.designer,
                    weights["designer"].as_f64().expect("designer")
                );
                assert_eq!(
                    config.weights.critic,
                    weights["critic"].as_f64().expect("critic")
                );
                assert_eq!(
                    config.weights.brand,
                    weights["brand"].as_f64().expect("brand")
                );
                assert_eq!(config.weights.a11y, weights["a11y"].as_f64().expect("a11y"));
                assert_eq!(config.weights.copy, weights["copy"].as_f64().expect("copy"));
                checked = true;
            }
            Some("validate") => {
                // 仅校验两边结论一致（合法/非法），错误消息措辞不追求逐字。
                let name = case["name"].as_str().expect("name");
                let config = mutation_config(name);
                let expected = case["ok"].as_bool().expect("ok");
                assert_eq!(
                    validate_config(&config).is_ok(),
                    expected,
                    "用例 {name}：上游 ok={expected}"
                );
            }
            Some("strip") => {
                let text = case["text"].as_str().expect("text");
                let expected = case["out"].as_str().expect("out");
                assert_eq!(strip_critique_grammar(text), expected, "剥离文本不一致");
            }
            _ => {}
        }
    }
    assert!(checked, "缺少默认配置用例");
}

/// 按上游用例名构造对应配置。
fn mutation_config(name: &str) -> CritiqueConfig {
    let mut config = default_critique_config();
    match name {
        "ok" => {}
        "maxRounds0" => config.max_rounds = 0,
        "maxRounds11" => config.max_rounds = 11,
        "maxRoundsFloat" => config.max_rounds = 0,
        "scoreScale0" => config.score_scale = 0,
        "scoreScale101" => config.score_scale = 101,
        "thresholdAbove" => config.score_threshold = 11.0,
        "thresholdTolerance" => config.score_threshold = 10.0 + 1e-10,
        "thresholdNegative" => config.score_threshold = -1.0,
        "perRoundTimeout" => config.per_round_timeout_ms = 999,
        "parserMaxBlock" => config.parser_max_block_bytes = 1023,
        "weightAbove" => config.weights.critic = 1.5,
        "weightNegative" => config.weights.copy = -0.1,
        "badPolicy" => config.fallback_policy = "nope",
        "maxConcurrent0" => config.max_concurrent_runs = 0,
        "castEmpty" => config.cast.clear(),
        other => panic!("未知配置用例 {other}"),
    }
    config
}

#[test]
fn constant_tables_match_upstream() {
    for case in cases(CONTRACT) {
        if case["fn"].as_str() != Some("constants") {
            continue;
        }
        let out = &case["out"];
        assert_eq!(names(&out["PANELIST_ROLES"]), PANELIST_ROLES.to_vec());
        assert_eq!(names(&out["FALLBACK_POLICIES"]), FALLBACK_POLICIES.to_vec());
        assert_eq!(names(&out["DEGRADED_REASONS"]), DEGRADED_REASONS.to_vec());
        assert_eq!(names(&out["FAILED_CAUSES"]), FAILED_CAUSES.to_vec());
        assert_eq!(names(&out["ROUND_DECISIONS"]), ROUND_DECISIONS.to_vec());
        assert_eq!(names(&out["SHIP_STATUSES"]), SHIP_STATUSES.to_vec());
        assert_eq!(
            names(&out["CRITIQUE_INLINE_TAGS"]),
            CRITIQUE_INLINE_TAGS.to_vec()
        );
        assert_eq!(
            names(&out["CRITIQUE_BLOCK_TAGS"]),
            CRITIQUE_BLOCK_TAGS.to_vec()
        );
        assert_eq!(
            out["CRITIQUE_PROTOCOL_VERSION"].as_u64().expect("version") as u32,
            CRITIQUE_PROTOCOL_VERSION
        );
        // 告警类型表上游比本地多一项占位，按集合比较前先对齐长度。
        let upstream_warnings = names(&out["PARSER_WARNING_KINDS"]);
        let local_warnings: Vec<String> = PARSER_WARNING_KINDS
            .iter()
            .map(|item| item.to_string())
            .collect();
        assert_eq!(local_warnings, upstream_warnings);
        return;
    }
    panic!("缺少常量用例");
}
