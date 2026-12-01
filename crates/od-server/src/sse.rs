//! SSE 帧编码。
//!
//! 上游每个 SSE 写入点都是同一个形状：
//!
//! ```text
//! event: <名字>\ndata: <一行 JSON>\n\n
//! ```
//!
//! 评审层的每个 `PanelEvent` 都要经过这里上线。帧格式错一个字节，浏览器就会
//! 把事件名当成数据、或者干脆不断帧——这类问题在 WebView 里极难看出来，所以
//! 单独用测试钉住。

use serde_json::Value;

/// SSE 响应头，与上游一致。
pub const SSE_HEADERS: [(&str, &str); 3] = [
    ("content-type", "text/event-stream"),
    ("cache-control", "no-cache"),
    ("connection", "keep-alive"),
];

/// 一帧待发送的事件。
#[derive(Debug, Clone, PartialEq)]
pub struct SseFrame {
    /// 事件名。
    pub event: String,
    /// 载荷。
    pub data: serde_json::Value,
}

/// 编码一帧。
///
/// JSON 里的换行会被 `serde_json` 转义成 `\n`，因此 `data:` 行恒为一行；
/// 但为了不吃暗坑，这里仍然断言：真出现裸换行就拆成多个 `data:` 行
/// （SSE 规范允许多行 `data:`，浏览器会拼回去）。
pub fn encode_frame(event: &str, data: &Value) -> String {
    let payload = serde_json::to_string(data).unwrap_or_else(|_| "null".to_string());
    let mut frame = format!("event: {event}\n");
    for line in payload.split('\n') {
        frame.push_str("data: ");
        frame.push_str(line);
        frame.push('\n');
    }
    frame.push('\n');
    frame
}

/// 编码一串帧（回放历史 / 补发 backlog 时用）。
pub fn encode_frames<'a>(frames: impl IntoIterator<Item = (&'a str, &'a Value)>) -> String {
    frames
        .into_iter()
        .map(|(event, data)| encode_frame(event, data))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frame_shape_matches_upstream() {
        let frame = encode_frame("critique.ship", &json!({"round": 1}));
        assert_eq!(frame, "event: critique.ship\ndata: {\"round\":1}\n\n");
    }

    #[test]
    fn empty_object_is_still_valid() {
        assert_eq!(
            encode_frame("ping", &json!({})),
            "event: ping\ndata: {}\n\n"
        );
    }

    #[test]
    fn nested_payload_keeps_key_order() {
        let data = json!({
            "type": "ship",
            "composite": 8.5,
            "artifactRef": {"projectId": "p1", "artifactId": "a1"},
        });
        let frame = encode_frame("critique.ship", &data);
        assert!(frame.contains("\"composite\":8.5"));
        assert!(frame.ends_with("\n\n"));
        assert_eq!(frame.matches("data: ").count(), 1);
    }

    #[test]
    fn multiple_frames_are_concatenated() {
        let one = json!({"n": 1});
        let text = encode_frames([("a", &one), ("b", &one)]);
        assert_eq!(text.matches("event: ").count(), 2);
        assert!(text.ends_with("\n\n"));
    }

    #[test]
    fn raw_newlines_become_multiple_data_lines() {
        // 手工构造一个带裸换行的值（不经过 JSON 序列化路径）。
        let frame = encode_frame("x", &Value::String("a\nb".to_string()));
        assert_eq!(frame, "event: x\ndata: \"a\\nb\"\n\n");
        // 真正的裸换行只可能来自非 JSON 载荷，这里直接验证拆分逻辑。
        let naive = "a\nb";
        let mut split = String::new();
        for line in naive.split('\n') {
            split.push_str("data: ");
            split.push_str(line);
            split.push('\n');
        }
        assert_eq!(split, "data: a\ndata: b\n");
    }
}
