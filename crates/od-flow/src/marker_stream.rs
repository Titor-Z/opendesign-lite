//! 流式 production marker 解析器。
//!
//! 一比一移植上游 `apps/daemon/src/strategies/od-next/production-marker.ts`
//! 的 `ProductionMarkerStream`。与 CLI 里按行批处理的实现不同，这里是流式的：
//! 分块边界、超长行、不可信来源（assistantText=false）都会影响结果。

use std::sync::OnceLock;

use regex::Regex;

/// 超长行的缓冲上限，与上游一致。
const LONG_LINE: usize = 4096;

fn fence_open_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})").expect("围栏开启正则"))
}

fn fence_close_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}(?:`+|~+)\s*$").expect("围栏关闭正则"))
}

fn quoted_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(?: {4}|\t| {0,3}>)").expect("引用正则"))
}

fn reserved_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^ {0,3}<?od-production-ready\b").expect("保留行正则"))
}

fn glued_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"<od-production-ready key="([a-f0-9]+)"?\s*/?>\s*$"#).expect("粘连标记正则")
    })
}

fn bare_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^ {0,3}od-production-ready key="([a-f0-9]+)"\s*$"#).expect("裸控制行正则")
    })
}

/// 反引号成对出现时判定处于行内代码中。
fn inside_inline_code(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut delimiter = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let mut run = 0usize;
        while index + run < bytes.len() && bytes[index + run] == b'`' {
            run += 1;
        }
        let mut escapes = 0usize;
        let mut back = index;
        while back > 0 && bytes[back - 1] == b'\\' {
            escapes += 1;
            back -= 1;
        }
        if !(delimiter == 0 && escapes % 2 == 1) {
            if delimiter == 0 {
                delimiter = run;
            } else if delimiter == run {
                delimiter = 0;
            }
        }
        index += run;
    }
    delimiter != 0
}

fn trailing_backslashes(text: &str) -> usize {
    text.bytes().rev().take_while(|byte| *byte == b'\\').count()
}

/// 把一行拆成内容与行尾，便于在内容上做锚定匹配。
fn split_ending(line: &str) -> (&str, &str) {
    if let Some(content) = line.strip_suffix("\r\n") {
        (content, "\r\n")
    } else if let Some(content) = line.strip_suffix('\n') {
        (content, "\n")
    } else {
        (line, "")
    }
}

/// 上游 `ProductionMarkerStream`。
pub struct ProductionMarkerStream {
    key: String,
    pending: String,
    fence: Option<String>,
    passthrough_line: bool,
    discarding_line: bool,
    matches: u32,
    last_was_marker: bool,
    line_trusted: bool,
}

impl ProductionMarkerStream {
    /// 用本轮 key 构造。
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            pending: String::new(),
            fence: None,
            passthrough_line: false,
            discarding_line: false,
            matches: 0,
            last_was_marker: false,
            line_trusted: true,
        }
    }

    /// 是否已经出现合法且位于末行的 marker。
    pub fn ready(&self) -> bool {
        self.matches >= 1 && self.last_was_marker
    }

    /// 喂入一段增量文本，返回应该展示给用户的可见文本。
    pub fn push(&mut self, chunk: &str, finishing: bool, assistant_text: bool) -> String {
        self.line_trusted &= assistant_text;
        self.pending.push_str(chunk);

        let mut output = String::new();
        while let Some(end) = self.pending.find('\n') {
            let line: String = self.pending.drain(..=end).collect();
            output.push_str(&self.line(&line));
            self.line_trusted = assistant_text;
        }

        if finishing {
            let rest = std::mem::take(&mut self.pending);
            output.push_str(&self.line(&rest));
        } else if self.pending.len() > LONG_LINE {
            // 超长且没有换行：不能无限缓冲，也不能把疑似控制行泄漏给用户。
            let reserved = reserved_re().is_match(&self.pending);
            if self.fence.is_none() {
                self.fence = fence_open_re()
                    .captures(&self.pending)
                    .and_then(|captures| captures.get(1).map(|m| m.as_str().to_string()));
            }
            self.discarding_line |= reserved;
            self.passthrough_line = true;
            self.last_was_marker = false;
            if !self.discarding_line {
                output.push_str(&self.pending);
            }
            self.pending.clear();
        }
        output
    }

    /// 处理一整行（含行尾），返回该行的可见部分。
    fn line(&mut self, line: &str) -> String {
        if self.passthrough_line {
            self.passthrough_line = false;
            let discard = self.discarding_line;
            self.discarding_line = false;
            return if discard {
                String::new()
            } else {
                line.to_string()
            };
        }

        let (content, ending) = split_ending(line);
        let fence_open = fence_open_re()
            .captures(line)
            .and_then(|captures| captures.get(1).map(|m| m.as_str().to_string()));
        let in_fence = self.fence.is_some();
        if let Some(fence) = fence_open.clone() {
            match self.fence.clone() {
                None => self.fence = Some(fence),
                Some(open) => {
                    let same_marker = fence.starts_with(open.chars().next().unwrap_or('`'));
                    if same_marker && fence.len() >= open.len() && fence_close_re().is_match(line) {
                        self.fence = None;
                    }
                }
            }
        }

        if !content.trim().is_empty() {
            self.last_was_marker = false;
        }

        if !in_fence && fence_open.is_none() && !quoted_re().is_match(line) {
            let matched = glued_re()
                .captures(content)
                .or_else(|| bare_re().captures(content));
            if let Some(captures) = matched {
                let whole = captures.get(0).expect("整段匹配必然存在");
                let key = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
                let prefix = &content[..whole.start()];
                let escaped = trailing_backslashes(prefix) % 2 == 1;
                if escaped || inside_inline_code(prefix) {
                    return line.to_string();
                }
                if self.line_trusted && !self.key.is_empty() && key == self.key {
                    self.matches += 1;
                    self.last_was_marker = true;
                }
                return if prefix.trim().is_empty() {
                    String::new()
                } else {
                    format!("{prefix}{ending}")
                };
            }
            // 形态不对的控制行只做展示清理，不构成信号。
            if reserved_re().is_match(line) {
                return String::new();
            }
        }
        line.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "5e819e50c013db87";

    #[test]
    fn accepts_a_terminal_marker() {
        let mut stream = ProductionMarkerStream::new(KEY);
        let visible = stream.push(
            &format!("Plan.\n<od-production-ready key=\"{KEY}\" />"),
            false,
            true,
        );
        let tail = stream.push("", true, true);
        assert_eq!(format!("{visible}{tail}"), "Plan.\n");
        assert!(stream.ready());
    }

    #[test]
    fn rejects_a_fenced_marker() {
        let mut stream = ProductionMarkerStream::new(KEY);
        stream.push(
            &format!("Plan.\n```\n<od-production-ready key=\"{KEY}\" />\n```\n"),
            true,
            true,
        );
        assert!(!stream.ready());
    }

    #[test]
    fn rejects_a_wrong_key() {
        let mut stream = ProductionMarkerStream::new(KEY);
        stream.push("Plan.\n<od-production-ready key=\"0000\" />", true, true);
        assert!(!stream.ready());
    }
}
