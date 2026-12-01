//! 打分：加权合成分、收敛判定、兜底轮次选择。
//!
//! 一比一移植上游 `apps/daemon/src/critique/scoreboard.ts`。

use crate::contract::{CritiqueConfig, RoleWeights};

/// 浮点比较容差，与上游一致。
const EPSILON: f64 = 1e-9;

/// 单轮各角色的分数，缺省表示该角色本轮未发言。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RoleScores {
    pub designer: Option<f64>,
    pub critic: Option<f64>,
    pub brand: Option<f64>,
    pub a11y: Option<f64>,
    pub copy: Option<f64>,
}

impl RoleScores {
    /// 按角色读取分数。
    pub fn get(&self, role: &str) -> Option<f64> {
        match role {
            "designer" => self.designer,
            "critic" => self.critic,
            "brand" => self.brand,
            "a11y" => self.a11y,
            "copy" => self.copy,
            _ => None,
        }
    }

    /// 按角色写入分数，未知角色忽略。
    pub fn set(&mut self, role: &str, score: f64) {
        match role {
            "designer" => self.designer = Some(score),
            "critic" => self.critic = Some(score),
            "brand" => self.brand = Some(score),
            "a11y" => self.a11y = Some(score),
            "copy" => self.copy = Some(score),
            _ => {}
        }
    }

    /// 按固定角色顺序遍历已打分的角色。
    fn present(&self) -> impl Iterator<Item = (&'static str, f64)> + '_ {
        [
            ("designer", self.designer),
            ("critic", self.critic),
            ("brand", self.brand),
            ("a11y", self.a11y),
            ("copy", self.copy),
        ]
        .into_iter()
        .filter_map(|(role, score)| score.map(|value| (role, value)))
    }
}

/// 单轮的累积状态。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundState {
    /// 轮次编号，从 1 开始。
    pub n: u32,
    /// 各角色分数。
    pub scores: RoleScores,
    /// 必须修的条数。
    pub must_fix: u32,
    /// 加权合成分。
    pub composite: f64,
}

impl RoundState {
    /// 新建一轮，合成分先置零（上游同样先置零再计算）。
    pub fn new(n: u32) -> Self {
        RoundState {
            n,
            scores: RoleScores::default(),
            must_fix: 0,
            composite: 0.0,
        }
    }
}

/// 加权合成分：缺席角色不参与，权重在在场的角色之间按比例重分配。
///
/// 无人打分或权重和约为零时返回 0。
pub fn compute_composite(scores: &RoleScores, weights: &RoleWeights) -> f64 {
    let present: Vec<(&str, f64)> = scores.present().collect();
    if present.is_empty() {
        return 0.0;
    }
    let total_weight: f64 = present
        .iter()
        .filter_map(|(role, _)| weights.of(role))
        .sum();
    if total_weight < EPSILON {
        return 0.0;
    }
    present
        .iter()
        .filter_map(|(role, score)| weights.of(role).map(|weight| (weight, score)))
        .map(|(weight, score)| (weight / total_weight) * score)
        .sum()
}

/// 单轮决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundDecision {
    /// 继续下一轮。
    Continue,
    /// 本轮可以交付。
    Ship,
}

impl RoundDecision {
    /// 与上游字符串一致的名字。
    pub fn as_str(self) -> &'static str {
        match self {
            RoundDecision::Continue => "continue",
            RoundDecision::Ship => "ship",
        }
    }
}

/// 收敛规则：合成分达到阈值（带 1e-9 容差）**且**无需必修项时交付。
pub fn decide_round(composite: f64, must_fix: u32, config: &CritiqueConfig) -> RoundDecision {
    if composite >= config.score_threshold - EPSILON && must_fix == 0 {
        return RoundDecision::Ship;
    }
    RoundDecision::Continue
}

/// 没有 `<SHIP>` 到来时的兜底轮次选择。
pub fn select_fallback_round(rounds: &[RoundState], policy: &str) -> Option<RoundState> {
    if rounds.is_empty() {
        return None;
    }
    match policy {
        "fail" => None,
        "ship_last" => rounds.last().copied(),
        // ship_best：合成分最高者胜；同分取轮次更大者。
        _ => {
            let mut best: Option<RoundState> = None;
            for round in rounds {
                let replace = match best {
                    None => true,
                    Some(current) => {
                        round.composite > current.composite + EPSILON
                            || ((round.composite - current.composite).abs() < EPSILON
                                && round.n > current.n)
                    }
                };
                if replace {
                    best = Some(*round);
                }
            }
            best
        }
    }
}

/// 合成分与模型自报值之间允许的偏差，超出即记 `composite_mismatch` 告警。
pub const COMPOSITE_TOLERANCE: f64 = 0.01;

/// 模型自报的合成分是否与 daemon 计算值不一致。
pub fn composite_mismatch(reported: f64, computed: f64) -> bool {
    (reported - computed).abs() > COMPOSITE_TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::default_critique_config;

    fn weights() -> RoleWeights {
        default_critique_config().weights
    }

    #[test]
    fn weights_redistribute_over_present_roles() {
        let mut scores = RoleScores::default();
        scores.set("critic", 8.0);
        // 只有 critic 在场，权重全部归它，合成分就是它自己的分。
        assert!((compute_composite(&scores, &weights()) - 8.0).abs() < 1e-12);
        assert!((compute_composite(&RoleScores::default(), &weights())).abs() < 1e-12);
    }

    #[test]
    fn ship_needs_threshold_and_no_must_fix() {
        let config = default_critique_config();
        assert_eq!(decide_round(8.0, 0, &config), RoundDecision::Ship);
        assert_eq!(decide_round(7.99, 0, &config), RoundDecision::Continue);
        assert_eq!(decide_round(9.5, 1, &config), RoundDecision::Continue);
    }

    #[test]
    fn fallback_policies() {
        let mut first = RoundState::new(1);
        first.composite = 7.0;
        let mut second = RoundState::new(2);
        second.composite = 9.0;
        let rounds = [first, second];
        assert_eq!(select_fallback_round(&rounds, "fail"), None);
        assert_eq!(select_fallback_round(&rounds, "ship_last").unwrap().n, 2);
        assert_eq!(select_fallback_round(&rounds, "ship_best").unwrap().n, 2);
        assert_eq!(select_fallback_round(&[], "ship_best"), None);
    }
}
