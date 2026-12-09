//! 项目分享状态：`GET /api/projects/:id/share-state`。
//!
//! 上游（`routes/collab-sync.ts:1797`）这个端点先要求工作区身份：没有身份直接
//! 409 `WORKSPACE_IDENTITY_REQUIRED`（已录制，见 `spec/cases/http/share-state-unbound`）。
//! 它读的是云端的公开文件发布记录（`readProjectShareState`），属于分发能力。
//!
//! 本构建是**单机版**，没有工作区身份、也没有任何发布记录，所以这里回答的是
//! 「事实」而不是「能力」：本项目从未分享过，绑定不存在，发布列表为空。
//! 依据 `rust/SURFACE.md` 的判定规则一（事实上的「没有」→ 200 + 空形状）。
//! 形状必须能通过前端 `isProjectShareHistory` 的校验：
//! `projectId` 相符、`hasEverShared` 为布尔、`bindingExists === hasEverShared`、
//! `publications` 为数组（未分享时必须为空）。
//!
//! 与上游的差异（409 → 200 空形状）登记在 `rust/REPLAY.md` 与
//! `parity/replay-guard.mjs` 的预期差异表里。

use serde_json::{Value, json};

/// 「本项目从未分享」的响应体。
///
/// 三个字段的取值由上游 `ProjectShareHistoryResponse` 的含义决定：
/// * `hasEverShared: false` —— 没有发布过任何文件；
/// * `bindingExists: false` —— 与上一项必须相等，前端把它当作一致性断言；
/// * `publications: []` —— 未分享时上游也只允许空数组。
pub fn never_shared(project_id: &str) -> Value {
    json!({
        "projectId": project_id,
        "bindingExists": false,
        "hasEverShared": false,
        "publications": [],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 复刻前端 `isProjectShareHistory` 的四个条件：
    /// 任一条不满足，删除确认框就会退回「出错了，请重试。」。
    #[test]
    fn shape_passes_the_client_validator() {
        let body = never_shared("p1");
        assert_eq!(body["projectId"], json!("p1"));
        assert!(body["hasEverShared"].is_boolean());
        assert_eq!(body["bindingExists"], body["hasEverShared"]);
        assert!(body["publications"].is_array());
        // 未分享时必须以空数组表达，不能塞占位行。
        assert_eq!(body["publications"], json!([]));
    }

    #[test]
    fn project_id_is_echoed_not_invented() {
        assert_eq!(never_shared("abc")["projectId"], json!("abc"));
    }
}
