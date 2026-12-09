//! 评论桥注入：把上游 `apps/web/src/runtime/comment-bridge.ts` 的
//! `injectCommentBridge(doc, initialCommentMode)` 搬到 Rust。
//!
//! 脚本本体（约 7.4 KB）来自 `parity/extract-comment-bridge.mjs`：用 tsx 直接
//! 加载上游 TS 源码调用该函数，切出注入块落成资产，**不是手抄**。
//! 开/关两态只差 `var commentEnabled = false;` → `true;`，抽取脚本已校验。
//!
//! 这套桥负责：元素点选回报（`od:comment-target`）、目标列表（`od:comment-targets`）、
//! 滚动同步、画笔轨迹（`od:pod-stroke` / `od:pod-select`）。它只服务 `srcdoc`
//! 形态的预览；URL 形态的 `/raw` 预览走 `od-preview-bridge` 的 selection 桥。

use od_preview_bridge::insert_before_body_close;

/// 上游注入的 `<script data-od-comment-bridge>…</script>`（关闭态）。
const COMMENT_BRIDGE: &str = include_str!("../assets/comment-bridge.html");

/// 上游的开关字面量。
const MODE_OFF: &str = "var commentEnabled = false;";
/// 打开态替换后的字面量。
const MODE_ON: &str = "var commentEnabled = true;";

/// 把评论桥注入文档：`</body>` 之前，找不到 body 闭合就追加到末尾。
///
/// 与上游一致地**不做幂等检查**：重复调用会注入两次。
pub fn inject(doc: &str, initial_comment_mode: bool) -> String {
    let script = if initial_comment_mode {
        COMMENT_BRIDGE.replace(MODE_OFF, MODE_ON)
    } else {
        COMMENT_BRIDGE.to_string()
    };
    insert_before_body_close(doc, &script)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "<!DOCTYPE html>\n<html><head><title>t</title></head><body><p>hi</p></body></html>";

    /// 注入点在 `</body>` 之前，脚本完整且只出现一次。
    #[test]
    fn injects_before_body_close() {
        let out = inject(DOC, false);
        let script_at = out.find("<script data-od-comment-bridge>").expect("脚本");
        let body_close = out.find("</body>").expect("body");
        assert!(script_at < body_close);
        assert_eq!(out.matches("<script data-od-comment-bridge>").count(), 1);
        assert!(out.trim_end().ends_with("</html>"));
    }

    /// 关闭态保留上游原文，打开态只改 `commentEnabled` 一个开关。
    #[test]
    fn mode_toggles_only_the_enabled_flag() {
        let off = inject(DOC, false);
        let on = inject(DOC, true);
        assert!(off.contains(MODE_OFF));
        assert!(on.contains(MODE_ON));
        assert_eq!(on, off.replace(MODE_OFF, MODE_ON));
    }

    /// 没有 `</body>` 时追加到末尾（上游同样退化成 append）。
    #[test]
    fn falls_back_to_append_without_body_close() {
        let out = inject("<p>hi</p>", false);
        assert!(out.starts_with("<p>hi</p>"));
        assert!(out.contains("<script data-od-comment-bridge>"));
    }

    /// 注释里的 `</body>` 不是插入点。
    #[test]
    fn ignores_body_close_inside_comment() {
        let doc = "<html><body><!-- </body> --><p>x</p></body></html>";
        let out = inject(doc, false);
        let script_at = out.find("<script data-od-comment-bridge>").expect("脚本");
        let real_close = out.rfind("</body>").expect("body");
        assert!(script_at > out.find("-->").expect("注释结束"));
        assert!(script_at < real_close);
    }
}
