//! 上线棘轮：给定滚动窗口内的每日一致性数据，给出「升 / 保 / 降」的建议。
//!
//! 一比一移植上游 `apps/daemon/src/critique/ratchet.ts`（`evaluateRollout`），
//! 包括原因文案——它会被 operator 直接读到，措辞不同就是行为不同。

use std::collections::{BTreeMap, BTreeSet};

/// 上线阶段。
pub const PHASE_ORDER: [&str; 4] = ["M0", "M1", "M2", "M3"];

fn next_phase(phase: &str) -> Option<&'static str> {
    let index = PHASE_ORDER.iter().position(|known| *known == phase)?;
    PHASE_ORDER.get(index + 1).copied()
}

fn prev_phase(phase: &str) -> Option<&'static str> {
    let index = PHASE_ORDER.iter().position(|known| *known == phase)?;
    if index == 0 {
        return None;
    }
    PHASE_ORDER.get(index - 1).copied()
}

/// 一日一适配器的一致性数字。
#[derive(Debug, Clone)]
pub struct ConformanceDay {
    /// ISO 日期 `YYYY-MM-DD`。
    pub date: String,
    /// 适配器标识。
    pub adapter: String,
    /// 达到 `shipped` 的比例，0..=1。
    pub shipped_rate: f64,
    /// 零 `parser_warning` 的比例，0..=1。
    pub clean_parse_rate: f64,
    /// 当天总运行数。
    pub total_runs: f64,
}

/// 棘轮给出的建议。
#[derive(Debug, Clone, PartialEq)]
pub enum RatchetDecision {
    /// 保持当前阶段。
    Hold {
        /// 当前阶段。
        current: String,
        /// 人读的原因。
        reason: String,
        /// 窗口内达标的整天数。
        passing_days: u32,
        /// 窗口内有数据的整天数。
        observed_days: u32,
    },
    /// 升阶。
    Promote {
        /// 原阶段。
        from: String,
        /// 新阶段。
        to: String,
        /// 达标天数。
        evidence_days: u32,
    },
    /// 降阶。
    Demote {
        /// 原阶段。
        from: String,
        /// 新阶段。
        to: String,
        /// 人读的原因。
        reason: String,
    },
}

/// 评估参数。
#[derive(Debug, Clone)]
pub struct EvaluateParams {
    /// 当前阶段。
    pub current: String,
    /// 日一致性数据，顺序无关。
    pub history: Vec<ConformanceDay>,
    /// 窗口天数，默认 14。
    pub window_days: Option<f64>,
    /// 每日 shipped 率下限，默认 0.90。
    pub shipped_threshold: Option<f64>,
    /// 每日清洁解析率下限，默认 0.95。
    pub clean_parse_threshold: Option<f64>,
    /// 时间锚点（毫秒，UTC），默认调用方提供的当天。
    pub now_ms: i64,
}

/// 天数（1970-01-01 起）→ 民用日期，Howard Hinnant 算法。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 上游 `isoDay`：UTC 日期，`YYYY-MM-DD`。
fn iso_day(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// 上游 `rollingWindowDates`：从今天往回数 `window_days` 天（含今天）。
fn rolling_window_dates(now_ms: i64, window_days: u32) -> BTreeSet<String> {
    (0..window_days)
        .map(|offset| iso_day(now_ms - i64::from(offset) * 86_400_000))
        .collect()
}

/// JS 的 `(x * 100).toFixed(0)`：四舍五入到整数百分比。
fn percent(value: f64) -> String {
    format!("{:.0}", value * 100.0)
}

/// 评估棘轮：纯函数，输入数据、输出建议。
pub fn evaluate_rollout(params: &EvaluateParams) -> RatchetDecision {
    let raw_window = params.window_days.unwrap_or(14.0);
    let raw_shipped = params.shipped_threshold.unwrap_or(0.90);
    let raw_clean = params.clean_parse_threshold.unwrap_or(0.95);

    // 入口防御：非法窗口或阈值一律保持，绝不因「零证据」而升阶。
    if !raw_window.is_finite() || raw_window <= 0.0 {
        return RatchetDecision::Hold {
            current: params.current.clone(),
            reason: format!("invalid windowDays: {}", js_number_text(raw_window)),
            passing_days: 0,
            observed_days: 0,
        };
    }
    if !raw_shipped.is_finite() || !(0.0..=1.0).contains(&raw_shipped) {
        return RatchetDecision::Hold {
            current: params.current.clone(),
            reason: format!("invalid shippedThreshold: {}", js_number_text(raw_shipped)),
            passing_days: 0,
            observed_days: 0,
        };
    }
    if !raw_clean.is_finite() || !(0.0..=1.0).contains(&raw_clean) {
        return RatchetDecision::Hold {
            current: params.current.clone(),
            reason: format!("invalid cleanParseThreshold: {}", js_number_text(raw_clean)),
            passing_days: 0,
            observed_days: 0,
        };
    }

    let window_days = raw_window.floor() as u32;
    let shipped_threshold = raw_shipped;
    let clean_parse_threshold = raw_clean;
    let window_dates = rolling_window_dates(params.now_ms, window_days);

    // 按天聚合，跨适配器用 totalRuns 加权 —— 是加权均值，不是均值之均值。
    struct DayAgg {
        runs: f64,
        shipped: f64,
        clean: f64,
    }
    let mut by_day: BTreeMap<String, DayAgg> = BTreeMap::new();
    for row in &params.history {
        if !window_dates.contains(&row.date) {
            continue;
        }
        if !row.total_runs.is_finite() || row.total_runs <= 0.0 {
            continue;
        }
        if !row.shipped_rate.is_finite() || !(0.0..=1.0).contains(&row.shipped_rate) {
            continue;
        }
        if !row.clean_parse_rate.is_finite() || !(0.0..=1.0).contains(&row.clean_parse_rate) {
            continue;
        }
        let agg = by_day.entry(row.date.clone()).or_insert(DayAgg {
            runs: 0.0,
            shipped: 0.0,
            clean: 0.0,
        });
        agg.runs += row.total_runs;
        agg.shipped += row.shipped_rate * row.total_runs;
        agg.clean += row.clean_parse_rate * row.total_runs;
    }

    let mut passing_days = 0u32;
    let mut demote_day: Option<String> = None;
    let demote_floor = shipped_threshold / 2.0;
    for date in &window_dates {
        let Some(agg) = by_day.get(date) else {
            continue;
        };
        let shipped_rate = agg.shipped / agg.runs;
        let clean_rate = agg.clean / agg.runs;
        if shipped_rate >= shipped_threshold && clean_rate >= clean_parse_threshold {
            passing_days += 1;
        }
        if shipped_rate < demote_floor && demote_day.is_none() {
            demote_day = Some(date.clone());
        }
    }
    let observed_days = by_day.len() as u32;

    if let Some(date) = demote_day {
        if let Some(to) = prev_phase(&params.current) {
            return RatchetDecision::Demote {
                from: params.current.clone(),
                to: to.to_string(),
                reason: format!(
                    "fleet shipped-rate fell below {}% on {date}",
                    percent(demote_floor)
                ),
            };
        }
        return RatchetDecision::Hold {
            current: params.current.clone(),
            reason: format!("would demote (shipped-rate floor breach on {date}) but already at M0"),
            passing_days,
            observed_days,
        };
    }

    if passing_days >= window_days {
        if let Some(to) = next_phase(&params.current) {
            return RatchetDecision::Promote {
                from: params.current.clone(),
                to: to.to_string(),
                evidence_days: passing_days,
            };
        }
        return RatchetDecision::Hold {
            current: params.current.clone(),
            reason: format!(
                "would promote ({passing_days} consecutive passing days) but already at M3"
            ),
            passing_days,
            observed_days,
        };
    }

    RatchetDecision::Hold {
        current: params.current.clone(),
        reason: if observed_days < window_days {
            format!("insufficient data: {observed_days} / {window_days} days observed")
        } else {
            format!(
                "near-miss: {passing_days} / {window_days} days cleared the {}% / {}% thresholds",
                percent(shipped_threshold),
                percent(clean_parse_threshold)
            )
        },
        passing_days,
        observed_days,
    }
}

/// JS 的 `String(number)`：整数不带小数点。
fn js_number_text(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        return format!("{}", value as i64);
    }
    format!("{value}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, shipped: f64, clean: f64, runs: f64) -> ConformanceDay {
        ConformanceDay {
            date: date.to_string(),
            adapter: "claude".to_string(),
            shipped_rate: shipped,
            clean_parse_rate: clean,
            total_runs: runs,
        }
    }

    /// 2026-05-13T00:00:00Z
    const NOW: i64 = 1_778_630_400_000;

    #[test]
    fn full_window_promotes() {
        let history: Vec<ConformanceDay> = (0..14)
            .map(|offset| {
                day(
                    &iso_day(NOW - i64::from(offset) * 86_400_000),
                    0.95,
                    0.99,
                    10.0,
                )
            })
            .collect();
        let decision = evaluate_rollout(&EvaluateParams {
            current: "M1".to_string(),
            history,
            window_days: None,
            shipped_threshold: None,
            clean_parse_threshold: None,
            now_ms: NOW,
        });
        assert_eq!(
            decision,
            RatchetDecision::Promote {
                from: "M1".to_string(),
                to: "M2".to_string(),
                evidence_days: 14,
            }
        );
    }

    #[test]
    fn gaps_hold() {
        let decision = evaluate_rollout(&EvaluateParams {
            current: "M1".to_string(),
            history: vec![day(&iso_day(NOW), 0.99, 0.99, 5.0)],
            window_days: None,
            shipped_threshold: None,
            clean_parse_threshold: None,
            now_ms: NOW,
        });
        match decision {
            RatchetDecision::Hold {
                reason,
                observed_days,
                ..
            } => {
                assert_eq!(observed_days, 1);
                assert_eq!(reason, "insufficient data: 1 / 14 days observed");
            }
            other => panic!("应当是保持，实际 {other:?}"),
        }
    }

    #[test]
    fn sustained_breakage_demotes() {
        let decision = evaluate_rollout(&EvaluateParams {
            current: "M2".to_string(),
            history: vec![day(&iso_day(NOW), 0.30, 0.99, 10.0)],
            window_days: None,
            shipped_threshold: None,
            clean_parse_threshold: None,
            now_ms: NOW,
        });
        match decision {
            RatchetDecision::Demote { from, to, reason } => {
                assert_eq!(from, "M2");
                assert_eq!(to, "M1");
                assert_eq!(
                    reason,
                    format!("fleet shipped-rate fell below 45% on {}", iso_day(NOW))
                );
            }
            other => panic!("应当降阶，实际 {other:?}"),
        }
    }
}
