//! `<od-done>` 标记：渲染、取 key、剥离。
//!
//! 一比一移植上游 `packages/contracts/src/api/done-marker.ts`。
//!
//! **一个容易搞反的语义**：上游注释写得很清楚——
//! 「The live event stream keeps its markers — that is where the chat client
//! reads the boundary from.」（`stripDoneMarkers` 的 docblock）
//!
//! 也就是说：
//! * **流式推送里保留** `<od-done>`，前端靠它判断回合边界；
//! * **落库的助手正文里剥掉**，避免复制、导出、旧渲染路径把协议原文暴露给用户。
//!
//! 所以「流里看到 od-done」不是 bug；该剥的地方是持久化那一步。

use std::sync::OnceLock;

use regex::Regex;

/// 任意一个 `<od-done …>` 标签（不论 key 是否合法）。
fn done_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)<od-done\b[^>]*>").expect("od-done 标签"))
}

/// key 属性的提取：引号可选，字符集受限（防止用属性夹带标记）。
fn done_key_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)\bkey\s*=\s*["']?([A-Za-z0-9_-]{4,64})["']?"#).expect("od-done key")
    })
}

/// 剥离所有 `<od-done …>` 标签。用于**落库的正文**，不用于流。
///
/// 调用方注意：这是语境无关的替换。如果正文里引用了被围栏包住的标记，需要
/// 调用方自己先做围栏判断——上游也是这么分工的。
pub fn strip_done_markers(text: &str) -> String {
    if text.is_empty() || !text.contains('<') {
        return text.to_string();
    }
    done_tag_re().replace_all(text, "").to_string()
}

/// 从一段文本里取第一个 `<od-done key="…">` 的 key。
pub fn done_key_from_text(text: &str) -> Option<String> {
    let tag = done_tag_re().find(text)?;
    let captures = done_key_re().captures(tag.as_str())?;
    captures.get(1).map(|value| value.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_every_occurrence_regardless_of_key_validity() {
        let text = "Done <od-done key=\"abcd1234\"/> and again <OD-DONE key=x/>.";
        assert_eq!(strip_done_markers(text), "Done  and again .");
    }

    #[test]
    fn leaves_text_without_markers_untouched() {
        assert_eq!(strip_done_markers("plain text"), "plain text");
        assert_eq!(strip_done_markers(""), "");
    }

    #[test]
    fn extracts_the_key() {
        assert_eq!(
            done_key_from_text("x<od-done key=\"a7f3c91ed2b40561\"/>"),
            Some("a7f3c91ed2b40561".to_string())
        );
        // 引号可省。
        assert_eq!(
            done_key_from_text("<od-done key=abcd/>"),
            Some("abcd".to_string())
        );
        // 没有 key 就没有。
        assert_eq!(done_key_from_text("<od-done/>"), None);
        // 太短的 key 不认（上游字符集是 4..=64）。
        assert_eq!(done_key_from_text("<od-done key=\"abc\"/>"), None);
    }

    #[test]
    fn does_not_strip_code_fenced_marker_automatically() {
        // 语境无关：围栏里的标记同样会被剥掉。需要保留的调用方自己先判断围栏。
        let text = "```\n<od-done key=\"abcd\"/>\n```";
        assert_eq!(strip_done_markers(text), "```\n\n```");
    }

    #[test]
    fn matches_only_whole_tag_names() {
        // `<od-donex>` 不是我们的标记。
        assert_eq!(strip_done_markers("<od-donex/>"), "<od-donex/>");
    }
}
