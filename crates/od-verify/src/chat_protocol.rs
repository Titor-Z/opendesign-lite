//! 协议跳过区间与 question-form 扫描。
//!
//! 一比一移植上游 `artifacts/chat-protocol-context.ts` 的
//! `chatProtocolSkipRanges` 与 `api/question-form-markup.ts` 的
//! `scanQuestionForms` / `countRenderableQuestionForms` /
//! `emittedRenderableQuestionForm`。
//!
//! 这两个函数回答同一个问题：一段可见文本里到底有没有「用户能填的表单」。
//! 代码块、`<od-card>` 正文里的标签都不算。

use std::sync::OnceLock;

use regex::Regex;

use crate::od_card::{OdCardSegment, split_on_od_cards};
use crate::question_form::{find_question_form_close_tag, question_form_body_is_renderable};

/// 协议区间，左闭右开。
pub type SkipRange = (usize, usize);

fn fence_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^```(?:[A-Za-z0-9_][A-Za-z0-9_+-]*)?\s*$").expect("围栏开"))
}

fn fence_close_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^```\s*$").expect("围栏闭"))
}

fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^#{1,4}\s+").expect("标题行"))
}

fn bullet_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*[-*+]\s+").expect("无序列表"))
}

fn ordered_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*[0-9]+\.\s+").expect("有序列表"))
}

fn card_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)<od-card[^>]*>").expect("卡片开标签"))
}

fn card_close_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)</od-card>").expect("卡片闭标签"))
}

fn form_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)<(?:question-form|ask-question)\b[^>]*>").expect("表单开标签")
    })
}

fn form_open_capture_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)<(question-form|ask-question)\b[^>]*>").expect("表单开标签（带捕获）")
    })
}

/// 行类型，决定后续如何计算块边界。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Blank,
    Fence,
    Standalone,
    Paragraph,
}

/// 预算好的行索引。
struct MarkdownLine {
    start: usize,
    end: usize,
    next: usize,
    kind: LineKind,
    closes_fence: bool,
    next_boundary: usize,
    next_fence_close: usize,
}

/// 上游 `isChatProtocolStandaloneLine`：标题与列表项自成一块。
fn is_standalone_line(line: &str) -> bool {
    heading_re().is_match(line) || bullet_re().is_match(line) || ordered_re().is_match(line)
}

fn line_kind(line: &str, has_newline: bool) -> LineKind {
    if has_newline && fence_open_re().is_match(line) {
        return LineKind::Fence;
    }
    if line.trim().is_empty() {
        return LineKind::Blank;
    }
    if is_standalone_line(line) {
        return LineKind::Standalone;
    }
    LineKind::Paragraph
}

/// 上游 `markdownLines`：一次扫描建好行索引与两个前视边界。
fn markdown_lines(text: &str) -> Vec<MarkdownLine> {
    let mut lines: Vec<MarkdownLine> = Vec::new();
    let mut start = 0usize;
    while start < text.len() {
        let eol = text[start..].find('\n').map(|offset| start + offset);
        let end = eol.unwrap_or(text.len());
        let line = &text[start..end];
        let next = eol.map(|value| value + 1).unwrap_or(end);
        lines.push(MarkdownLine {
            start,
            end,
            next,
            kind: line_kind(line, eol.is_some()),
            closes_fence: eol.is_some() && fence_close_re().is_match(line),
            next_boundary: text.len(),
            next_fence_close: text.len(),
        });
        start = next;
    }

    let mut boundary = text.len();
    let mut fence_close = text.len();
    for line in lines.iter_mut().rev() {
        line.next_boundary = boundary;
        line.next_fence_close = fence_close;
        if line.kind != LineKind::Paragraph {
            boundary = line.start;
        }
        if line.closes_fence {
            fence_close = line.next;
        }
    }
    lines
}

/// 上游 `readQuestionFormPayloadAt`：在 `open_start` 处若能读到一张完整可渲染表单，
/// 返回它内部正文的区间（不含开标签，含闭标签）。
pub fn read_question_form_payload_at(text: &str, open_start: usize) -> Option<SkipRange> {
    let slice = text.get(open_start..)?;
    let captures = form_open_capture_re().captures(slice)?;
    let whole = captures.get(0)?;
    if whole.start() != 0 {
        return None;
    }
    let open_end = open_start + whole.end();
    let tag_name = captures
        .get(1)
        .map(|m| m.as_str().to_lowercase())
        .unwrap_or_else(|| "question-form".to_string());
    let close_tag = format!("</{tag_name}>");
    let close_start = find_question_form_close_tag(text, open_end, &close_tag);
    if close_start < 0 {
        return None;
    }
    let close_start = close_start as usize;
    if !question_form_body_is_renderable(&text[open_end..close_start]) {
        return None;
    }
    Some((open_end, close_start + close_tag.len()))
}

/// 上游 `chatProtocolSkipRanges`：代码与协议载荷都是数据，不构成独立提问。
pub fn chat_protocol_skip_ranges(
    text: &str,
    read_form_payload: &mut dyn FnMut(&str, usize) -> Option<SkipRange>,
) -> Vec<SkipRange> {
    let lines = markdown_lines(text);
    let ticks: Vec<usize> = text.match_indices('`').map(|(index, _)| index).collect();
    let opens: Vec<(usize, usize)> = card_open_re()
        .find_iter(text)
        .filter(|found| {
            let after = found.start() + "<od-card".len();
            matches!(
                text.as_bytes().get(after),
                Some(b' ' | b'\t' | b'\n' | b'\r' | b'>')
            )
        })
        .map(|found| (found.start(), found.end()))
        .collect();
    let closes: Vec<(usize, usize)> = card_close_re()
        .find_iter(text)
        .map(|found| (found.start(), found.end()))
        .collect();
    let forms: Vec<usize> = form_open_re()
        .find_iter(text)
        .map(|found| found.start())
        .collect();

    let mut result: Vec<SkipRange> = Vec::new();
    let mut cursor = 0usize;
    let mut line_index = 0usize;
    let mut tick_index = 0usize;
    let mut open_index = 0usize;
    let mut close_index = 0usize;
    let mut form_index = 0usize;

    while cursor < text.len() {
        while lines
            .get(line_index)
            .is_some_and(|line| line.next <= cursor)
        {
            line_index += 1;
        }
        let Some(line) = lines.get(line_index) else {
            break;
        };
        // 协议块可能在中途结束，剩余部分按新的 Markdown 片段重新分类。
        let kind = if cursor == line.start {
            line.kind
        } else {
            line_kind(&text[cursor..line.end], line.next > line.end)
        };

        match kind {
            LineKind::Blank => {
                cursor = line.next;
                continue;
            }
            LineKind::Fence => {
                result.push((cursor, line.next_fence_close));
                cursor = line.next_fence_close;
                continue;
            }
            _ => {}
        }

        let block_end = if kind == LineKind::Standalone {
            line.end
        } else {
            line.next_boundary
        };
        let mut protocol_ended = false;

        while cursor < block_end {
            while ticks.get(tick_index).is_some_and(|tick| *tick < cursor) {
                tick_index += 1;
            }
            while opens.get(open_index).is_some_and(|open| open.0 < cursor) {
                open_index += 1;
            }
            while forms.get(form_index).is_some_and(|form| *form < cursor) {
                form_index += 1;
            }

            let tick = ticks.get(tick_index).copied().unwrap_or(text.len());
            let open = opens.get(open_index);
            let open_start = open.map(|entry| entry.0).unwrap_or(text.len());
            let form_start = forms.get(form_index).copied().unwrap_or(text.len());

            if tick.min(open_start).min(form_start) >= block_end {
                break;
            }

            if tick < open_start && tick < form_start {
                let next_tick = ticks.get(tick_index + 1).copied().unwrap_or(text.len());
                // 单个反引号无法构成空区间，第二个才可能开启非空行内代码。
                if next_tick > tick + 1 && next_tick < block_end {
                    result.push((tick, next_tick + 1));
                    cursor = next_tick + 1;
                } else {
                    cursor = tick + 1;
                }
                continue;
            }

            if form_start < open_start {
                form_index += 1;
                match read_form_payload(text, form_start) {
                    Some(payload) => {
                        result.push(payload);
                        cursor = payload.1;
                        protocol_ended = true;
                        break;
                    }
                    None => {
                        cursor = form_start + 1;
                        continue;
                    }
                }
            }

            let Some(open) = open else { break };
            open_index += 1;
            while closes
                .get(close_index)
                .is_some_and(|close| close.0 < open.1)
            {
                close_index += 1;
            }
            let close = closes.get(close_index);
            let end = close.map(|entry| entry.1).unwrap_or(text.len());
            let recognized = match close {
                None => true,
                Some(_) => split_on_od_cards(&text[open.0..end])
                    .iter()
                    .any(|segment| matches!(segment, OdCardSegment::Card { .. })),
            };
            if recognized {
                result.push((open.0, end));
                cursor = end;
                protocol_ended = true;
                break;
            }
            // 不合法的卡片标记仍然属于 Markdown。
            cursor = open.0 + 1;
        }

        if !protocol_ended {
            cursor = block_end;
        }
    }
    result
}

/// 一段文本对 `<question-form>` 的处理结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuestionFormScan {
    /// 闭合且正文可渲染的块，界面会渲染成表单。
    pub renderable: usize,
    /// 闭合但正文不合约的块，界面按正文显示。
    pub unrenderable: usize,
    /// 有开标签但没有闭合标签，也没有可重试的内层开标签。
    pub unterminated: bool,
}

/// 上游 `findNestedQuestionFormOpen`：在 `[from, until)` 里找下一个开标签。
fn find_nested_question_form_open(text: &str, from: usize, until: usize) -> Option<usize> {
    if until <= from {
        return None;
    }
    let slice = text.get(from..until)?;
    form_open_re().find(slice).map(|found| from + found.start())
}

/// 上游 `scanQuestionForms`：分类文本里每一个表单标记。
pub fn scan_question_forms(text: &str) -> QuestionFormScan {
    let mut scan = QuestionFormScan::default();
    if text.is_empty() {
        return scan;
    }
    let protected = chat_protocol_skip_ranges(text, &mut read_question_form_payload_at);
    let mut protected_index = 0usize;
    let mut cursor = 0usize;

    while cursor < text.len() {
        let Some(found) = form_open_re().find(&text[cursor..]) else {
            return scan;
        };
        let captures = form_open_capture_re()
            .captures(&text[cursor..])
            .expect("同一位置必然能取到捕获");
        let tag_name = captures
            .get(1)
            .map(|m| m.as_str().to_lowercase())
            .unwrap_or_else(|| "question-form".to_string());
        let close_tag = format!("</{tag_name}>");
        let open_start = cursor + found.start();
        let open_end = cursor + found.end();

        while protected
            .get(protected_index)
            .is_some_and(|range| range.1 <= open_start)
        {
            protected_index += 1;
        }
        if let Some(range) = protected.get(protected_index)
            && open_start >= range.0
            && open_start < range.1
        {
            cursor = open_end;
            continue;
        }

        let close_index = find_question_form_close_tag(text, open_end, &close_tag);
        if close_index == -1 {
            match find_nested_question_form_open(text, open_end, text.len()) {
                None => {
                    scan.unterminated = true;
                    return scan;
                }
                Some(resume) => {
                    cursor = resume;
                    continue;
                }
            }
        }
        let close_index = close_index as usize;
        if question_form_body_is_renderable(&text[open_end..close_index]) {
            scan.renderable += 1;
            cursor = close_index + close_tag.len();
            continue;
        }
        match find_nested_question_form_open(text, open_end, close_index) {
            None => {
                scan.unrenderable += 1;
                cursor = close_index + close_tag.len();
            }
            Some(resume) => cursor = resume,
        }
    }
    scan
}

/// 可渲染表单的数量。
pub fn count_renderable_question_forms(text: &str) -> usize {
    scan_question_forms(text).renderable
}

/// 文本里是否存在可渲染的表单。
pub fn emitted_renderable_question_form(text: &str) -> bool {
    count_renderable_question_forms(text) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_in_code_fence_is_not_a_question() {
        let text = "```\n<question-form>{\"questions\":[{\"id\":\"a\"}]}</question-form>\n```";
        assert!(!emitted_renderable_question_form(text));
    }

    #[test]
    fn renderable_form_is_counted() {
        let text = "<question-form>{\"questions\":[{\"id\":\"a\"}]}</question-form>";
        assert_eq!(count_renderable_question_forms(text), 1);
    }

    #[test]
    fn unterminated_form_is_reported() {
        let scan = scan_question_forms("<question-form>no body");
        assert!(scan.unterminated);
        assert_eq!(scan.renderable, 0);
    }
}
