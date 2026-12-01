//! Design Jury 协议 v1 的流式解析器。
//!
//! 一比一移植上游 `apps/daemon/src/critique/parsers/v1.ts` 与 `errors.ts`。
//! 上游是 async generator，这里改成"喂完所有分块后返回事件列表"：
//! 出错时保留出错前已经产生的事件，与调用方消费 generator 的观察结果一致。
//!
//! 契约里最容易被移植搞坏的三点：
//! 1. 分块边界不影响事件序列；
//! 2. 出错前已发出的事件必须保留；
//! 3. 错误类型本身可区分（Oversize / Malformed / MissingArtifact）。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Value, json};

/// 上游 `MalformedBlockError` / `OversizeBlockError` / `MissingArtifactError`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JuryErrorKind {
    /// 结构损坏：标签不配对、顺序错误、块内出现非法内容。
    MalformedBlock,
    /// 单个块超过 `parser_max_block_bytes`。
    OversizeBlock,
    /// SHIP 缺少非空 ARTIFACT，或第 1 轮没有 designer 的 ARTIFACT。
    MissingArtifact,
}

impl JuryErrorKind {
    /// 与上游 `error.name` 一致，供调用方与真值比对。
    pub fn name(self) -> &'static str {
        match self {
            JuryErrorKind::MalformedBlock => "MalformedBlockError",
            JuryErrorKind::OversizeBlock => "OversizeBlockError",
            JuryErrorKind::MissingArtifact => "MissingArtifactError",
        }
    }
}

/// 一个解析错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JuryError {
    /// 错误类型。
    pub kind: JuryErrorKind,
    /// 错误信息，保留上游的英文措辞以便对照。
    pub message: String,
}

impl JuryError {
    fn new(kind: JuryErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

/// SHIP 里 ARTIFACT 的侧信道载荷。正文不进事件，避免广播给客户端。
#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactPayload {
    /// SHIP 声明的轮次。
    pub round: f64,
    /// `<ARTIFACT mime="…">` 的 mime，缺省为空串。
    pub mime: String,
    /// 去掉 CDATA 包裹后的正文。
    pub body: String,
}

/// 解析器选项，对应上游 `ParserOptions`。
#[derive(Debug, Clone)]
pub struct ParserOptions {
    /// 运行标识，写进每个事件。
    pub run_id: String,
    /// 适配器标识（当前事件不携带，保留以备 v2）。
    pub adapter: String,
    /// 单块字节上限。
    pub parser_max_block_bytes: usize,
    /// 项目标识，写进 ship 事件的 artifactRef。
    pub project_id: String,
    /// 产物标识，写进 ship 事件的 artifactRef。
    pub artifact_id: String,
}

impl Default for ParserOptions {
    fn default() -> Self {
        Self {
            run_id: String::new(),
            adapter: String::new(),
            parser_max_block_bytes: 65_536,
            project_id: String::new(),
            artifact_id: String::new(),
        }
    }
}

/// 解析结果：事件、侧信道载荷、以及可能出现的错误。
#[derive(Debug, Default)]
pub struct ParseOutcome {
    /// 已发出的事件，出错前的部分保留。
    pub events: Vec<Value>,
    /// ARTIFACT 侧信道载荷。
    pub artifacts: Vec<ArtifactPayload>,
    /// 出现的错误；无错为 `None`。
    pub error: Option<JuryError>,
}

fn known_roles(name: &str) -> bool {
    matches!(name, "designer" | "critic" | "brand" | "a11y" | "copy")
}

/// JS 的 `Number(x)` 语义：空串为 0，非数字为 NaN。
fn js_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

/// 数字的 JSON 形式。JS 的 `JSON.stringify(8.0)` 输出 `8`，而 serde 会输出
/// `8.0`，因此整数值统一落成整数，保证与上游逐字节一致。
fn num(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

struct State {
    buf: String,
    consumed: usize,
    run_id: String,
    project_id: String,
    artifact_id: String,
    protocol_version: f64,
    score_scale: f64,
    parser_max_block_bytes: usize,
    in_run: bool,
    current_round: Option<f64>,
    rounds_closed: u32,
    ship_seen: bool,
    designer_artifact_in_round1: bool,
    round_must_fixes: BTreeMap<String, Vec<String>>,
}

impl State {
    fn new(options: &ParserOptions) -> Self {
        Self {
            buf: String::new(),
            consumed: 0,
            run_id: options.run_id.clone(),
            project_id: options.project_id.clone(),
            artifact_id: options.artifact_id.clone(),
            protocol_version: 1.0,
            score_scale: 10.0,
            parser_max_block_bytes: options.parser_max_block_bytes,
            in_run: false,
            current_round: None,
            rounds_closed: 0,
            ship_seen: false,
            designer_artifact_in_round1: false,
            round_must_fixes: BTreeMap::new(),
        }
    }
}

fn dim_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?s)<DIM\s+name="([^"]+)"\s+score="([^"]+)">(.*?)</DIM>"#).expect("DIM 正则")
    })
}

fn must_fix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<MUST_FIX>(.*?)</MUST_FIX>").expect("MUST_FIX 正则"))
}

fn attr_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"([a-zA-Z_]+)\s*=\s*"([^"]*)""#).expect("属性正则"))
}

fn round_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^<ROUND\s+([^>]*)>").expect("ROUND 正则"))
}

fn artifact_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<ARTIFACT\b([^>]*)>").expect("ARTIFACT 正则"))
}

fn cdata_tail_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\]\]>\s*</ARTIFACT>").expect("CDATA 尾正则"))
}

fn summary_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<SUMMARY>(.*?)</SUMMARY>").expect("SUMMARY 正则"))
}

fn reason_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<REASON>(.*?)</REASON>").expect("REASON 正则"))
}

fn panelist_nested_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<PANELIST[\s>]").expect("PANELIST 嵌套正则"))
}

fn designer_artifact_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<ARTIFACT\b").expect("ARTIFACT 检测正则"))
}

/// 上游 `parseAttrs`：后出现的同名属性覆盖先出现的。
fn parse_attrs(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for capture in attr_re().captures_iter(text) {
        let key = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
        let value = capture.get(2).map(|m| m.as_str()).unwrap_or_default();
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

/// 上游 `isOutOfRange`。
fn is_out_of_range(value: f64, scale: f64) -> bool {
    if !value.is_finite() {
        return true;
    }
    value < 0.0 || value > scale
}

/// 上游 `clampScore`。
fn clamp_score(value: f64, scale: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value < 0.0 {
        return 0.0;
    }
    if value > scale {
        return scale;
    }
    value
}

/// 上游 `indexOfOutsideCdata`：跳过 CDATA 区间后再匹配。
fn index_of_outside_cdata(source: &str, needle: &str, start_offset: usize) -> Option<usize> {
    let mut index = start_offset;
    while index < source.len() {
        if source[index..].starts_with("<![CDATA[") {
            let offset = source[index + "<![CDATA[".len()..].find("]]>")?;
            index += "<![CDATA[".len() + offset + "]]>".len();
            continue;
        }
        if source[index..].starts_with(needle) {
            return Some(index);
        }
        index += 1;
        while index < source.len() && !source.is_char_boundary(index) {
            index += 1;
        }
    }
    None
}

/// 上游 `extractArtifactBlock` 的返回值。
struct ArtifactBlock {
    attr_text: String,
    body: String,
    block_end: usize,
}

fn extract_artifact_block(source: &str) -> Option<ArtifactBlock> {
    let opener = artifact_open_re().captures(source)?;
    let whole_end = opener.get(0)?.end();
    let attr_text = opener
        .get(1)
        .map(|m| m.as_str())
        .unwrap_or_default()
        .to_string();
    let remainder = &source[whole_end..];
    let trimmed = remainder.trim_start();
    let leading = remainder.len() - trimmed.len();

    if trimmed.starts_with("<![CDATA[") {
        let inner_start = leading + "<![CDATA[".len();
        let tail = cdata_tail_re().find(&remainder[inner_start..])?;
        return Some(ArtifactBlock {
            attr_text,
            body: remainder[inner_start..inner_start + tail.start()].to_string(),
            block_end: whole_end + inner_start + tail.end(),
        });
    }

    let close = index_of_outside_cdata(remainder, "</ARTIFACT>", 0)?;
    Some(ArtifactBlock {
        attr_text,
        body: remainder[..close].to_string(),
        block_end: whole_end + close + "</ARTIFACT>".len(),
    })
}

/// 上游 `normalizeMustFixTarget`：小写化并把连续空白压成单空格。
fn normalize_must_fix_target(text: &str) -> String {
    let lowered = text.trim().to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut last_was_space = true;
    for ch in lowered.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                out.push(' ');
            }
            last_was_space = true;
            continue;
        }
        out.push(ch);
        last_was_space = false;
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// 上游 `hasRequiredDebateDisagreement`：非终局轮必须有 critic 与专家的分歧。
fn has_required_debate_disagreement(round_must_fixes: &BTreeMap<String, Vec<String>>) -> bool {
    let collect = |roles: &[&str]| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for role in roles {
            for text in round_must_fixes.get(*role).into_iter().flatten() {
                let target = normalize_must_fix_target(text);
                if !target.is_empty() && !out.contains(&target) {
                    out.push(target);
                }
            }
        }
        out
    };
    let critic = collect(&["critic"]);
    let specialists = collect(&["brand", "a11y", "copy"]);
    if critic.is_empty() || specialists.is_empty() {
        return false;
    }
    critic.len() != specialists.len() || critic.iter().any(|target| !specialists.contains(target))
}

/// 解析一段分块序列。分块边界不影响结果，这是契约的一部分。
pub fn parse<I>(chunks: I, options: &ParserOptions) -> ParseOutcome
where
    I: IntoIterator<Item = String>,
{
    let mut state = State::new(options);
    let mut outcome = ParseOutcome::default();

    for chunk in chunks {
        state.buf.push_str(&chunk);
        if let Err(error) = drain(&mut state, &mut outcome) {
            outcome.error = Some(error);
            return outcome;
        }
        if state.buf.len() > state.parser_max_block_bytes {
            outcome.error = Some(JuryError::new(
                JuryErrorKind::OversizeBlock,
                format!(
                    "block exceeded {} bytes at position {}",
                    state.parser_max_block_bytes, state.consumed
                ),
            ));
            return outcome;
        }
    }

    if let Err(error) = drain(&mut state, &mut outcome) {
        outcome.error = Some(error);
        return outcome;
    }

    if state.in_run && !state.ship_seen {
        outcome.error = Some(JuryError::new(
            JuryErrorKind::MalformedBlock,
            format!(
                "CRITIQUE_RUN never closed (no </CRITIQUE_RUN> and no <SHIP>) at position {}",
                state.consumed
            ),
        ));
    }
    outcome
}

fn drain(state: &mut State, outcome: &mut ParseOutcome) -> Result<(), JuryError> {
    let buf = std::mem::take(&mut state.buf);
    let mut cursor = 0usize;
    let result = drain_inner(
        state,
        &buf,
        &mut cursor,
        &mut outcome.events,
        &mut outcome.artifacts,
    );
    state.consumed += cursor;
    state.buf = buf[cursor..].to_string();
    result
}

fn drain_inner(
    state: &mut State,
    buf: &str,
    cursor: &mut usize,
    events: &mut Vec<Value>,
    artifacts: &mut Vec<ArtifactPayload>,
) -> Result<(), JuryError> {
    while *cursor < buf.len() {
        let slice = &buf[*cursor..];

        // <CRITIQUE_RUN ...>
        if slice.starts_with("<CRITIQUE_RUN ") {
            let Some(close) = slice.find('>') else { break };
            let attrs = parse_attrs(&slice["<CRITIQUE_RUN".len()..close]);
            state.protocol_version = js_number(attr(&attrs, "version").unwrap_or("1"));
            let declared_scale = js_number(attr(&attrs, "scale").unwrap_or("10"));
            state.score_scale = if declared_scale.is_finite() && declared_scale > 0.0 {
                declared_scale
            } else {
                10.0
            };
            state.in_run = true;
            events.push(json!({
                "type": "run_started",
                "runId": state.run_id,
                "protocolVersion": num(state.protocol_version),
                "cast": ["designer", "critic", "brand", "a11y", "copy"],
                "maxRounds": num(js_number(attr(&attrs, "maxRounds").unwrap_or("3"))),
                "threshold": num(js_number(attr(&attrs, "threshold").unwrap_or("8.0"))),
                "scale": num(state.score_scale),
            }));
            *cursor += close + 1;
            continue;
        }

        // <ROUND n="N">
        if let Some(captures) = round_open_re().captures(slice) {
            let at = state.consumed + *cursor;
            if !state.in_run {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<ROUND> at position {at} appeared before <CRITIQUE_RUN>"),
                ));
            }
            let attrs = parse_attrs(captures.get(1).map(|m| m.as_str()).unwrap_or_default());
            let round = js_number(attr(&attrs, "n").unwrap_or(""));
            state.current_round = round.is_finite().then_some(round);
            state.round_must_fixes.clear();
            *cursor += captures.get(0).map(|m| m.end()).unwrap_or(0);
            continue;
        }

        // <PANELIST ...>...</PANELIST>
        if slice.starts_with("<PANELIST ")
            || slice.starts_with("<PANELIST\t")
            || slice.starts_with("<PANELIST\n")
        {
            let at = state.consumed + *cursor;
            if !state.in_run {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<PANELIST> at position {at} appeared before <CRITIQUE_RUN>"),
                ));
            }
            let Some(close_idx) = slice.find("</PANELIST>") else {
                break;
            };
            let block_bytes = slice[..close_idx + "</PANELIST>".len()].len();
            if block_bytes > state.parser_max_block_bytes {
                return Err(JuryError::new(
                    JuryErrorKind::OversizeBlock,
                    format!(
                        "PANELIST block of {block_bytes} bytes exceeded {} at position {at}",
                        state.parser_max_block_bytes
                    ),
                ));
            }
            let Some(head_end) = slice.find('>') else {
                break;
            };
            if head_end >= close_idx {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!(
                        "<PANELIST> opening tag at position {at} has no closing > before </PANELIST>"
                    ),
                ));
            }
            let head = &slice["<PANELIST".len()..head_end];
            let body = &slice[head_end + 1..close_idx];
            if panelist_nested_re().is_match(body) {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!(
                        "PANELIST block at position {at} never closed before the next <PANELIST opening"
                    ),
                ));
            }
            let attrs = parse_attrs(head);
            let role = attr(&attrs, "role").unwrap_or("").to_string();
            if !known_roles(&role) {
                events.push(json!({
                    "type": "parser_warning",
                    "runId": state.run_id,
                    "kind": "unknown_role",
                    "position": at,
                }));
                *cursor += close_idx + "</PANELIST>".len();
                continue;
            }
            let Some(round) = state.current_round else {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!(
                        "PANELIST at position {at} appeared before a valid <ROUND n=\"...\"> opening"
                    ),
                ));
            };
            events.push(json!({
                "type": "panelist_open",
                "runId": state.run_id,
                "round": num(round),
                "role": role,
            }));
            emit_inner(state, events, &role, round, body);
            let raw_score = js_number(attr(&attrs, "score").unwrap_or("0"));
            let score = clamp_score(raw_score, state.score_scale);
            if is_out_of_range(raw_score, state.score_scale) {
                events.push(json!({
                    "type": "parser_warning",
                    "runId": state.run_id,
                    "kind": "score_clamped",
                    "position": at,
                }));
            }
            events.push(json!({
                "type": "panelist_close",
                "runId": state.run_id,
                "round": num(round),
                "role": role,
                "score": num(score),
            }));
            *cursor += close_idx + "</PANELIST>".len();
            continue;
        }

        // <ROUND_END ...>...</ROUND_END>
        if slice.starts_with("<ROUND_END ") {
            let at = state.consumed + *cursor;
            if !state.in_run {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<ROUND_END> at position {at} appeared before <CRITIQUE_RUN>"),
                ));
            }
            let Some(close_idx) = slice.find("</ROUND_END>") else {
                break;
            };
            let block_bytes = slice[..close_idx + "</ROUND_END>".len()].len();
            if block_bytes > state.parser_max_block_bytes {
                return Err(JuryError::new(
                    JuryErrorKind::OversizeBlock,
                    format!(
                        "ROUND_END block of {block_bytes} bytes exceeded {} at position {at}",
                        state.parser_max_block_bytes
                    ),
                ));
            }
            let Some(head_end) = slice.find('>') else {
                break;
            };
            if head_end >= close_idx {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!(
                        "<ROUND_END> opening tag at position {at} has no closing > before </ROUND_END>"
                    ),
                ));
            }
            let attrs = parse_attrs(&slice["<ROUND_END".len()..head_end]);
            let inner = &slice[head_end + 1..close_idx];
            let reason = reason_re()
                .captures(inner)
                .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
                .unwrap_or_default();
            let decision = if attr(&attrs, "decision") == Some("ship") {
                "ship"
            } else {
                "continue"
            };

            // 协议 v1 要求 designer 在第 1 轮必发恰好一个 ARTIFACT。
            if state.current_round == Some(1.0) && !state.designer_artifact_in_round1 {
                return Err(JuryError::new(
                    JuryErrorKind::MissingArtifact,
                    format!("round 1 closed at position {at} without designer ARTIFACT"),
                ));
            }
            if decision == "continue" && !has_required_debate_disagreement(&state.round_must_fixes)
            {
                events.push(json!({
                    "type": "parser_warning",
                    "runId": state.run_id,
                    "kind": "weak_debate",
                    "position": at,
                }));
            }
            events.push(json!({
                "type": "round_end",
                "runId": state.run_id,
                "round": num(js_number(attr(&attrs, "n").unwrap_or(""))),
                "composite": num(js_number(attr(&attrs, "composite").unwrap_or("0"))),
                "mustFix": num(js_number(attr(&attrs, "must_fix").unwrap_or("0"))),
                "decision": decision,
                "reason": reason,
            }));
            state.current_round = None;
            state.rounds_closed += 1;
            *cursor += close_idx + "</ROUND_END>".len();
            continue;
        }

        // </ROUND>
        if slice.starts_with("</ROUND>") {
            *cursor += "</ROUND>".len();
            continue;
        }

        // <SHIP ...>...</SHIP>
        if slice.starts_with("<SHIP ") {
            let at = state.consumed + *cursor;
            if !state.in_run {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<SHIP> at position {at} appeared before <CRITIQUE_RUN>"),
                ));
            }
            if state.rounds_closed == 0 {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<SHIP> at position {at} appeared before any <ROUND_END>"),
                ));
            }
            let Some(close_idx) = index_of_outside_cdata(slice, "</SHIP>", 0) else {
                break;
            };
            let block_bytes = slice[..close_idx + "</SHIP>".len()].len();
            if block_bytes > state.parser_max_block_bytes {
                return Err(JuryError::new(
                    JuryErrorKind::OversizeBlock,
                    format!(
                        "SHIP block of {block_bytes} bytes exceeded {} at position {at}",
                        state.parser_max_block_bytes
                    ),
                ));
            }
            if state.ship_seen {
                events.push(json!({
                    "type": "parser_warning",
                    "runId": state.run_id,
                    "kind": "duplicate_ship",
                    "position": at,
                }));
                *cursor += close_idx + "</SHIP>".len();
                continue;
            }
            state.ship_seen = true;
            let Some(head_end) = slice.find('>') else {
                break;
            };
            if head_end >= close_idx {
                return Err(JuryError::new(
                    JuryErrorKind::MalformedBlock,
                    format!("<SHIP> opening tag at position {at} has no closing > before </SHIP>"),
                ));
            }
            let attrs = parse_attrs(&slice["<SHIP".len()..head_end]);
            let inner = &slice[head_end + 1..close_idx];

            let Some(block) = extract_artifact_block(inner) else {
                return Err(JuryError::new(
                    JuryErrorKind::MissingArtifact,
                    format!(
                        "<SHIP> at position {at} contains no <ARTIFACT> block or the block is empty"
                    ),
                ));
            };
            if block.body.trim().is_empty() {
                return Err(JuryError::new(
                    JuryErrorKind::MissingArtifact,
                    format!(
                        "<SHIP> at position {at} contains no <ARTIFACT> block or the block is empty"
                    ),
                ));
            }
            let artifact_attrs = parse_attrs(&block.attr_text);
            let mime = attr(&artifact_attrs, "mime").unwrap_or("").to_string();
            // SUMMARY 只在 ARTIFACT 之后搜索，避免正文里的假 SUMMARY 抢走摘要。
            let summary = summary_re()
                .captures(&inner[block.block_end..])
                .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
                .unwrap_or_default();
            let raw_status = attr(&attrs, "status").unwrap_or("");
            let status = if matches!(
                raw_status,
                "shipped" | "below_threshold" | "timed_out" | "interrupted"
            ) {
                raw_status
            } else {
                "shipped"
            };
            let ship_round = js_number(attr(&attrs, "round").unwrap_or("0"));
            artifacts.push(ArtifactPayload {
                round: ship_round,
                mime,
                body: block.body,
            });
            events.push(json!({
                "type": "ship",
                "runId": state.run_id,
                "round": num(ship_round),
                "composite": num(js_number(attr(&attrs, "composite").unwrap_or("0"))),
                "status": status,
                "artifactRef": { "projectId": state.project_id, "artifactId": state.artifact_id },
                "summary": summary,
            }));
            *cursor += close_idx + "</SHIP>".len();
            continue;
        }

        // </CRITIQUE_RUN>
        if slice.starts_with("</CRITIQUE_RUN>") {
            state.in_run = false;
            *cursor += "</CRITIQUE_RUN>".len();
            continue;
        }

        let Some(ch) = slice.chars().next() else {
            break;
        };
        if matches!(ch, ' ' | '\n' | '\r' | '\t') {
            *cursor += 1;
            continue;
        }
        if ch == '<' {
            break;
        }
        if state.in_run {
            let at = state.consumed + *cursor;
            return Err(JuryError::new(
                JuryErrorKind::MalformedBlock,
                format!("unexpected character \"{ch}\" at position {at}"),
            ));
        }
        *cursor += ch.len_utf8();
    }
    Ok(())
}

/// 上游 `emitInner`：从 PANELIST 正文里抽 DIM 与 MUST_FIX。
fn emit_inner(state: &mut State, events: &mut Vec<Value>, role: &str, round: f64, inner: &str) {
    for captures in dim_re().captures_iter(inner) {
        let name = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
        let raw_score = js_number(captures.get(2).map(|m| m.as_str()).unwrap_or_default());
        let note = captures
            .get(3)
            .map(|m| m.as_str().trim())
            .unwrap_or_default();
        let dim_score = clamp_score(raw_score, state.score_scale);
        if is_out_of_range(raw_score, state.score_scale) {
            events.push(json!({
                "type": "parser_warning",
                "runId": state.run_id,
                "kind": "score_clamped",
                "position": state.consumed,
            }));
        }
        events.push(json!({
            "type": "panelist_dim",
            "runId": state.run_id,
            "round": num(round),
            "role": role,
            "dimName": name,
            "dimScore": num(dim_score),
            "dimNote": note,
        }));
    }

    for captures in must_fix_re().captures_iter(inner) {
        let text = captures
            .get(1)
            .map(|m| m.as_str().trim().to_string())
            .unwrap_or_default();
        state
            .round_must_fixes
            .entry(role.to_string())
            .or_default()
            .push(text.clone());
        events.push(json!({
            "type": "panelist_must_fix",
            "runId": state.run_id,
            "round": num(round),
            "role": role,
            "text": text,
        }));
    }

    if role == "designer" && round == 1.0 && designer_artifact_re().is_match(inner) {
        state.designer_artifact_in_round1 = true;
    }
}
