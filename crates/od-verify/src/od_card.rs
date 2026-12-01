//! `<od-card>` 的分段与解析。
//!
//! 一比一移植上游 `packages/contracts/src/artifacts/od-card.ts` 的
//! `splitOnOdCards` 与 `tryParseOdCard`：只有整块通过字段校验才算卡片，
//! 否则原样留在正文里。`question-form` 扫描靠它区分「卡片正文」与「真的在问用户」。

use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Map, Value, json};

/// 允许的卡片类型。
const OD_CARD_KINDS: [&str; 5] = [
    "task-brief",
    "memory-applied",
    "verify-scorecard",
    "rule-proposal",
    "brand-browser-assist",
];

fn open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)<(od-card)\b([^>]*)>").expect("卡片开标签正则"))
}

fn attrs_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(\w+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("卡片属性正则"))
}

fn fence_head_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^```(?:json)?\s*").expect("围栏头正则"))
}

fn fence_tail_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)```\s*$").expect("围栏尾正则"))
}

/// 一个分段：正文或已解析的卡片。
#[derive(Debug, Clone, PartialEq)]
pub enum OdCardSegment {
    /// 普通正文。
    Text(String),
    /// 解析成功的卡片，`raw` 是原始块文本。
    Card {
        /// 卡片内容，字段与上游一致。
        card: Value,
        /// 原始块（含标签）。
        raw: String,
    },
}

/// 把正文按卡片切分：合取为卡片，不合法则原样留在正文。
pub fn split_on_od_cards(input: &str) -> Vec<OdCardSegment> {
    let mut out: Vec<OdCardSegment> = Vec::new();
    let mut cursor = 0usize;
    while cursor < input.len() {
        let slice = &input[cursor..];
        let Some(captures) = open_re().captures(slice) else {
            out.push(OdCardSegment::Text(slice.to_string()));
            break;
        };
        let whole = captures.get(0).expect("整段匹配必然存在");
        let open_start = cursor + whole.start();
        let open_end = cursor + whole.end();
        let close_tag = "</od-card>";
        let Some(close_index) = find_close_tag(input, open_end, close_tag) else {
            // 未闭合：原样留在正文，不吞掉后续内容。
            out.push(OdCardSegment::Text(slice.to_string()));
            break;
        };
        if open_start > cursor {
            out.push(OdCardSegment::Text(input[cursor..open_start].to_string()));
        }
        let body = &input[open_end..close_index];
        let attrs = parse_attrs(captures.get(2).map(|m| m.as_str()).unwrap_or_default());
        let block_end = close_index + close_tag.len();
        match try_parse_od_card(body, &attrs) {
            Some(card) => out.push(OdCardSegment::Card {
                card,
                raw: input[open_start..block_end].to_string(),
            }),
            None => out.push(OdCardSegment::Text(
                input[open_start..block_end].to_string(),
            )),
        }
        cursor = block_end;
    }
    out
}

/// 正文里是否至少有一张可解析的卡片。
pub fn has_od_card(input: &str) -> bool {
    split_on_od_cards(input)
        .iter()
        .any(|segment| matches!(segment, OdCardSegment::Card { .. }))
}

/// 在 `from` 之后查找闭合标签，返回字节偏移。
fn find_close_tag(input: &str, from: usize, close_tag: &str) -> Option<usize> {
    let close_lower = close_tag.to_lowercase();
    let close_len = close_tag.len();
    let mut index = from;
    while index + close_len <= input.len() {
        if input.is_char_boundary(index)
            && input.is_char_boundary(index + close_len)
            && input[index..index + close_len].to_lowercase() == close_lower
        {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// 上游卡片属性解析：`key="value"` 或 `key='value'`，同名后者覆盖。
fn parse_attrs(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for captures in attrs_re().captures_iter(raw) {
        let key = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
        let value = captures
            .get(2)
            .or_else(|| captures.get(3))
            .map(|m| m.as_str())
            .unwrap_or_default();
        match out.iter_mut().find(|(existing, _)| existing == key) {
            Some(entry) => entry.1 = value.to_string(),
            None => out.push((key.to_string(), value.to_string())),
        }
    }
    out
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// 上游 `str`：只接受字符串并 trim，其他类型视为空串。
fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        _ => String::new(),
    }
}

/// 解析一张卡片；形状不符返回 `None`，调用方保留原文。
pub fn try_parse_od_card(body: &str, attrs: &[(String, String)]) -> Option<Value> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_head = fence_head_re().replace(trimmed, "");
    let stripped = fence_tail_re()
        .replace(&without_head, "")
        .trim()
        .to_string();
    let data: Value = serde_json::from_str(&stripped).ok()?;
    let Value::Object(object) = data else {
        return None;
    };

    let kind = normalize_kind(attr(attrs, "type"))
        .or_else(|| normalize_kind(object.get("kind").and_then(Value::as_str)))?;
    match kind.as_str() {
        "task-brief" => parse_task_brief(&object),
        "memory-applied" => parse_memory_applied(&object),
        "verify-scorecard" => parse_verify_scorecard(&object),
        "rule-proposal" => parse_rule_proposal(&object),
        "brand-browser-assist" => parse_brand_browser_assist(&object),
        _ => None,
    }
}

/// 上游 `normalizeKind`：小写并 trim 后必须是已知类型。
fn normalize_kind(raw: Option<&str>) -> Option<String> {
    let lower = raw?.to_lowercase().trim().to_string();
    OD_CARD_KINDS.contains(&lower.as_str()).then_some(lower)
}

fn parse_task_brief(object: &Map<String, Value>) -> Option<Value> {
    let title = text_of(object.get("title"));
    let summary = if text_of(object.get("summary")).is_empty() {
        title.clone()
    } else {
        text_of(object.get("summary"))
    };
    if summary.is_empty() {
        return None;
    }
    let fields: Vec<Value> = match object.get("fields") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|field| {
                let record = field.as_object()?;
                let label = text_of(record.get("label"));
                let value = text_of(record.get("value"));
                if label.is_empty() && value.is_empty() {
                    return None;
                }
                Some(json!({ "label": label, "value": value }))
            })
            .collect(),
        _ => Vec::new(),
    };
    let note = text_of(object.get("note"));
    let mut out = Map::new();
    out.insert("kind".into(), json!("task-brief"));
    out.insert("summary".into(), json!(summary));
    out.insert("fields".into(), Value::Array(fields));
    if !title.is_empty() && title != text_of(object.get("summary")) {
        out.insert("title".into(), json!(title));
    }
    if !note.is_empty() {
        out.insert("note".into(), json!(note));
    }
    Some(Value::Object(out))
}

fn parse_memory_applied(object: &Map<String, Value>) -> Option<Value> {
    let summary = text_of(object.get("summary"));
    if summary.is_empty() {
        return None;
    }
    let used: Vec<Value> = match object.get("used") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|entry| {
                let record = entry.as_object()?;
                let name = text_of(record.get("name"));
                if name.is_empty() {
                    return None;
                }
                let mut out = Map::new();
                out.insert(
                    "type".into(),
                    json!(normalize_memory_ref_type(record.get("type"))),
                );
                out.insert("name".into(), json!(name));
                let id = text_of(record.get("id"));
                if !id.is_empty() {
                    out.insert("id".into(), json!(id));
                }
                Some(Value::Object(out))
            })
            .collect(),
        _ => Vec::new(),
    };
    Some(json!({ "kind": "memory-applied", "summary": summary, "used": used }))
}

fn normalize_memory_ref_type(value: Option<&Value>) -> &'static str {
    match text_of(value).to_lowercase().as_str() {
        "feedback" => "feedback",
        "project" => "project",
        "reference" => "reference",
        "profile" => "profile",
        "rule" => "rule",
        _ => "user",
    }
}

fn parse_verify_scorecard(object: &Map<String, Value>) -> Option<Value> {
    let rows: Vec<Value> = match object.get("rows") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|row| {
                let record = row.as_object()?;
                let rule = text_of(record.get("rule"));
                if rule.is_empty() {
                    return None;
                }
                let mut out = Map::new();
                out.insert("rule".into(), json!(rule));
                out.insert(
                    "status".into(),
                    json!(normalize_row_status(record.get("status"))),
                );
                let note = text_of(record.get("note"));
                if !note.is_empty() {
                    out.insert("note".into(), json!(note));
                }
                Some(Value::Object(out))
            })
            .collect(),
        _ => Vec::new(),
    };
    if rows.is_empty() {
        return None;
    }
    let status = normalize_scorecard_status(object.get("status"), &rows);
    let mut out = Map::new();
    out.insert("kind".into(), json!("verify-scorecard"));
    out.insert("status".into(), json!(status));
    out.insert("rows".into(), Value::Array(rows));
    let summary = text_of(object.get("summary"));
    if !summary.is_empty() {
        out.insert("summary".into(), json!(summary));
    }
    Some(Value::Object(out))
}

fn normalize_row_status(value: Option<&Value>) -> &'static str {
    match text_of(value).to_lowercase().as_str() {
        "fail" | "failed" => "fail",
        "fixed" | "auto-fixed" | "autofixed" => "fixed",
        _ => "pass",
    }
}

fn normalize_scorecard_status(value: Option<&Value>, rows: &[Value]) -> &'static str {
    match text_of(value).to_lowercase().as_str() {
        "pass" => return "pass",
        "partial" => return "partial",
        "fail" => return "fail",
        _ => {}
    }
    let row_status = |wanted: &str| {
        rows.iter()
            .any(|row| row.get("status").and_then(Value::as_str) == Some(wanted))
    };
    if row_status("fail") {
        return "fail";
    }
    if row_status("fixed") {
        return "partial";
    }
    "pass"
}

fn parse_rule_proposal(object: &Map<String, Value>) -> Option<Value> {
    let name = text_of(object.get("name"));
    let assertion = text_of(object.get("assertion"));
    if name.is_empty() || assertion.is_empty() {
        return None;
    }
    let check = text_of(object.get("check"));
    let mut out = Map::new();
    out.insert("kind".into(), json!("rule-proposal"));
    out.insert("name".into(), json!(name));
    out.insert("assertion".into(), json!(assertion));
    out.insert(
        "check".into(),
        json!(if check.is_empty() {
            assertion.clone()
        } else {
            check
        }),
    );
    let description = text_of(object.get("description"));
    if !description.is_empty() {
        out.insert("description".into(), json!(description));
    }
    let rationale = text_of(object.get("rationale"));
    if !rationale.is_empty() {
        out.insert("rationale".into(), json!(rationale));
    }
    Some(Value::Object(out))
}

fn parse_brand_browser_assist(object: &Map<String, Value>) -> Option<Value> {
    let brand_id = text_of(object.get("brandId"));
    if brand_id.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("kind".into(), json!("brand-browser-assist"));
    out.insert("brandId".into(), json!(brand_id));
    for (field, key) in [
        ("browserTabId", "browserTabId"),
        ("url", "url"),
        ("reason", "reason"),
    ] {
        let value = text_of(object.get(key));
        if !value.is_empty() {
            out.insert(field.into(), json!(value));
        }
    }
    Some(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_card_is_split_out() {
        let text = "before <od-card type=\"task-brief\">{\"summary\":\"S\"}</od-card> after";
        let segments = split_on_od_cards(text);
        assert_eq!(segments.len(), 3);
        assert!(matches!(segments[1], OdCardSegment::Card { .. }));
        assert!(has_od_card(text));
    }

    #[test]
    fn malformed_card_stays_as_prose() {
        let text = "<od-card type=\"task-brief\">{}</od-card>";
        let segments = split_on_od_cards(text);
        assert_eq!(segments.len(), 1);
        assert!(matches!(segments[0], OdCardSegment::Text(_)));
        assert!(!has_od_card(text));
    }
}
