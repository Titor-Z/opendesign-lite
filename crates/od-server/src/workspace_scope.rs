//! 项目工作区作用域：`GET /api/projects/:id/workspace-scope`。
//!
//! 形状以 `web-vendor/packages/contracts/src/api/projects.ts` 的
//! `ProjectWorkspaceScopeResponse` 为准：`scope` 是**可辨识联合**（`kind` 判别），
//! 未绑定的本地项目为
//! `{ kind: "unbound", projectId, workspaceId: null, context: null }`。
//!
//! 为什么这层形状不能凑：前端 `validScopeForProject` 会校验
//! `scope.projectId === 请求的 projectId`、且 `unbound` 时 `workspaceId`/`context`
//! 必须为 `null`；校验失败按「作用域未就绪」处理，而
//! `projectResourceAuthority` 就停在 `pending` —— 文件预览永远停在骨架屏
//! （`FileViewerLoadingSkeleton`），既不报错也不请求 `/raw/`。
//!
//! 为什么必须实现：前端**轮询**这个端点（实测一次会话 215 次）。返回 501 时
//! 前端的轮询错误恢复会把页面重置——这是「每隔几秒页面变空白」的直接原因。
//! 单机构建里项目永远未绑定，所以 200 + `unbound` 是**事实**，不是占位。

use serde_json::{Value, json};

/// 未绑定项目的响应体：把项目 ID 一并回填，前端用它做身份校验。
pub fn workspace_scope(project_id: &str) -> Value {
    json!({
        "scope": {
            "kind": "unbound",
            "projectId": project_id,
            "workspaceId": null,
            "context": null,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_is_unbound_for_local_projects() {
        let body = workspace_scope("p-1");
        let scope = &body["scope"];
        assert_eq!(scope["kind"], "unbound");
        assert_eq!(scope["projectId"], "p-1");
        assert!(scope["workspaceId"].is_null());
        assert!(scope["context"].is_null());
    }
}
