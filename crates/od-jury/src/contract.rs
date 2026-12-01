//! 评审契约：角色、配置、状态枚举与剧场语法的剥离。
//!
//! 一比一移植上游 `packages/contracts/src/critique.ts` 的纯数据与纯函数部分
//! （schema 校验用类型 + 显式校验函数表达，其余部分是类型，Rust 编译期即保证）。

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

/// 评审团角色，顺序即 `cast` 默认顺序。
pub const PANELIST_ROLES: [&str; 5] = ["designer", "critic", "brand", "a11y", "copy"];

/// 未能产出合格产物时的兜底策略。
pub const FALLBACK_POLICIES: [&str; 3] = ["ship_best", "ship_last", "fail"];

/// 协议版本。
pub const CRITIQUE_PROTOCOL_VERSION: u32 = 1;

/// 退化原因。
pub const DEGRADED_REASONS: [&str; 5] = [
    "malformed_block",
    "oversize_block",
    "adapter_unsupported",
    "protocol_version_mismatch",
    "missing_artifact",
];

/// 失败原因。
pub const FAILED_CAUSES: [&str; 4] = [
    "cli_exit_nonzero",
    "per_round_timeout",
    "total_timeout",
    "orchestrator_internal",
];

/// 解析器告警类型。
pub const PARSER_WARNING_KINDS: [&str; 5] = [
    "weak_debate",
    "unknown_role",
    "score_clamped",
    "composite_mismatch",
    "duplicate_ship",
];

/// 单轮决策。
pub const ROUND_DECISIONS: [&str; 2] = ["continue", "ship"];

/// 终局状态。
pub const SHIP_STATUSES: [&str; 4] = ["shipped", "below_threshold", "timed_out", "interrupted"];

/// 脱壳留字的标记：里面那句话是给人看的。
pub const CRITIQUE_INLINE_TAGS: [&str; 4] = ["PANELIST", "MUST_FIX", "RESOLVED", "SHIP"];

/// 整条都是协议的标记。
pub const CRITIQUE_BLOCK_TAGS: [&str; 3] = ["CRITIQUE_RUN", "ROUND", "ROUND_END"];

/// 各角色权重，取值 0..=1。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleWeights {
    pub designer: f64,
    pub critic: f64,
    pub brand: f64,
    pub a11y: f64,
    pub copy: f64,
}

impl RoleWeights {
    /// 按角色取权重。
    pub fn of(&self, role: &str) -> Option<f64> {
        match role {
            "designer" => Some(self.designer),
            "critic" => Some(self.critic),
            "brand" => Some(self.brand),
            "a11y" => Some(self.a11y),
            "copy" => Some(self.copy),
            _ => None,
        }
    }
}

/// 一次评审的配置。
#[derive(Debug, Clone, PartialEq)]
pub struct CritiqueConfig {
    /// 总开关。
    pub enabled: bool,
    /// 评审团角色，不能为空，且必须是已知角色。
    pub cast: Vec<&'static str>,
    /// 最大轮次。
    pub max_rounds: u32,
    /// 打分上限。
    pub score_scale: u32,
    /// 通过阈值。
    pub score_threshold: f64,
    /// 角色权重。
    pub weights: RoleWeights,
    /// 单轮超时。
    pub per_round_timeout_ms: u64,
    /// 总超时。
    pub total_timeout_ms: u64,
    /// 单块字节上限。
    pub parser_max_block_bytes: usize,
    /// 兜底策略。
    pub fallback_policy: &'static str,
    /// 协议版本。
    pub protocol_version: u32,
    /// 并发上限。
    pub max_concurrent_runs: u32,
}

impl Default for CritiqueConfig {
    fn default() -> Self {
        default_critique_config()
    }
}

/// 上游 `defaultCritiqueConfig`。
pub fn default_critique_config() -> CritiqueConfig {
    CritiqueConfig {
        enabled: false,
        cast: PANELIST_ROLES.to_vec(),
        max_rounds: 3,
        score_scale: 10,
        score_threshold: 8.0,
        weights: RoleWeights {
            designer: 0.0,
            critic: 0.4,
            brand: 0.2,
            a11y: 0.2,
            copy: 0.2,
        },
        per_round_timeout_ms: 90_000,
        total_timeout_ms: 240_000,
        parser_max_block_bytes: 262_144,
        fallback_policy: "ship_best",
        protocol_version: CRITIQUE_PROTOCOL_VERSION,
        max_concurrent_runs: 4,
    }
}

/// 配置校验失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// cast 为空或含未知角色。
    Cast,
    /// 轮次不在 1..=10。
    MaxRounds,
    /// 打分上限不在 1..=100。
    ScoreScale,
    /// 阈值超出 [0, 100]。
    ScoreThresholdRange,
    /// 阈值大于打分上限。
    ScoreThresholdAboveScale,
    /// 超时小于 1000 毫秒。
    Timeout,
    /// 单块上限小于 1024 字节。
    ParserMaxBlockBytes,
    /// 权重不在 [0, 1]。
    Weight,
    /// 兜底策略未知。
    FallbackPolicy,
    /// 并发上限为 0。
    MaxConcurrentRuns,
}

impl ConfigError {
    /// 与上游 refine 消息对应的稳定标识。
    pub fn message(&self) -> &'static str {
        match self {
            ConfigError::Cast => "cast must contain at least one known panelist role",
            ConfigError::MaxRounds => "maxRounds must be an integer between 1 and 10",
            ConfigError::ScoreScale => "scoreScale must be an integer between 1 and 100",
            ConfigError::ScoreThresholdRange => "scoreThreshold must be between 0 and 100",
            ConfigError::ScoreThresholdAboveScale => "scoreThreshold must be <= scoreScale",
            ConfigError::Timeout => "timeouts must be at least 1000ms",
            ConfigError::ParserMaxBlockBytes => "parserMaxBlockBytes must be at least 1024",
            ConfigError::Weight => "weights must be between 0 and 1",
            ConfigError::FallbackPolicy => "fallbackPolicy must be a known policy",
            ConfigError::MaxConcurrentRuns => "maxConcurrentRuns must be at least 1",
        }
    }
}

/// 上游 `CritiqueConfigSchema` 的运行时校验（含跨字段的阈值检查）。
pub fn validate_config(config: &CritiqueConfig) -> Result<(), ConfigError> {
    if config.cast.is_empty()
        || config
            .cast
            .iter()
            .any(|role| !PANELIST_ROLES.contains(role))
    {
        return Err(ConfigError::Cast);
    }
    if !(1..=10).contains(&config.max_rounds) {
        return Err(ConfigError::MaxRounds);
    }
    if !(1..=100).contains(&config.score_scale) {
        return Err(ConfigError::ScoreScale);
    }
    if !(0.0..=100.0).contains(&config.score_threshold) {
        return Err(ConfigError::ScoreThresholdRange);
    }
    // 与上游一致保留 1e-9 容差：整数 scale 遇到带浮点误差的阈值仍算合法。
    if config.score_threshold > f64::from(config.score_scale) + 1e-9 {
        return Err(ConfigError::ScoreThresholdAboveScale);
    }
    if config.per_round_timeout_ms < 1000 || config.total_timeout_ms < 1000 {
        return Err(ConfigError::Timeout);
    }
    if config.parser_max_block_bytes < 1024 {
        return Err(ConfigError::ParserMaxBlockBytes);
    }
    let weights = config.weights;
    let all_weights = [
        weights.designer,
        weights.critic,
        weights.brand,
        weights.a11y,
        weights.copy,
    ];
    if all_weights
        .iter()
        .any(|weight| !(0.0..=1.0).contains(weight))
    {
        return Err(ConfigError::Weight);
    }
    if !FALLBACK_POLICIES.contains(&config.fallback_policy) {
        return Err(ConfigError::FallbackPolicy);
    }
    if config.max_concurrent_runs == 0 {
        return Err(ConfigError::MaxConcurrentRuns);
    }
    Ok(())
}

/// 剧场语法标签的正则：标签名后必须紧跟空白、`>` 或 `/`，避免吃掉 `<PANELISTS>`。
///
/// 上游用零宽前瞻 `(?=[\s/>])` 表达这个约束；Rust 的 `regex` 不支持 lookaround，
/// 因此改写成「可选的（空白或斜杠 + 非 `>` 字符）后再跟 `>`」，语义等价。
fn grammar_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"</?(?:PANELIST|MUST_FIX|RESOLVED|SHIP|CRITIQUE_RUN|ROUND|ROUND_END)(?:[\s/][^>]*)?>",
        )
        .expect("剧场语法正则")
    })
}

fn blank_runs_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\n{3,}").expect("空行折叠正则"))
}

/// 剥掉剧场语法，只摘标记、不吞标记之间的字；连续空行折成一段。
pub fn strip_critique_grammar(text: &str) -> String {
    if text.is_empty() || !text.contains('<') {
        return text.to_string();
    }
    let without_tags = grammar_tag_re().replace_all(text, "");
    if without_tags == text {
        return text.to_string();
    }
    blank_runs_re()
        .replace_all(&without_tags, "\n\n")
        .to_string()
}

/// 从事件对象里读角色，非已知角色返回 `None`。
pub fn panelist_role_of(event: &Value) -> Option<&'static str> {
    let role = event.get("role")?.as_str()?;
    PANELIST_ROLES.iter().copied().find(|known| *known == role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_upstream() {
        let config = default_critique_config();
        assert_eq!(config.max_rounds, 3);
        assert_eq!(config.score_scale, 10);
        assert!((config.score_threshold - 8.0).abs() < f64::EPSILON);
        assert!((config.weights.critic - 0.4).abs() < f64::EPSILON);
        assert!((config.weights.designer).abs() < f64::EPSILON);
        assert_eq!(config.parser_max_block_bytes, 262_144);
        validate_config(&config).expect("默认配置必须合法");
    }

    #[test]
    fn threshold_cannot_exceed_scale() {
        let mut config = default_critique_config();
        config.score_threshold = 11.0;
        assert_eq!(
            validate_config(&config),
            Err(ConfigError::ScoreThresholdAboveScale)
        );
        // 1e-9 容差内仍然合法。
        config.score_threshold = 10.0 + 1e-10;
        assert_eq!(validate_config(&config), Ok(()));
    }

    #[test]
    fn grammar_is_stripped_but_prose_kept() {
        let text = "<CRITIQUE_RUN version=\"1\">\n<PANELIST role=\"Critic\" score=\"9.0\">已完成</PANELIST>";
        // 标签之间的换行属于正文，不能被吞掉；仅 3 个以上连续换行会被折叠。
        assert_eq!(strip_critique_grammar(text), "\n已完成");
        assert_eq!(strip_critique_grammar("<PANELISTS>"), "<PANELISTS>");
        assert_eq!(strip_critique_grammar("no tags"), "no tags");
    }
}
