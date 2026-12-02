//! 项目工作区作用域：`GET /api/projects/:id/workspace-scope`。
//!
//! 上游形状（routes/project/index.ts:5164 起）：`{ scope }`，未绑定的本地项目
//! `scope` 为 `unbound`。
//!
//! 为什么必须实现：前端**轮询**这个端点（实测一次会话 215 次）。返回 501 时
//! 前端的轮询错误恢复会把页面重置——这是「每隔几秒页面变空白」的直接原因。
//! 单机构建里项目永远未绑定，所以 200 + `unbound` 是**事实**，不是占位。

use serde_json::{Value, json};

/// 未绑定项目的响应体。
pub fn workspace_scope() -> Value {
    json!({ "scope": "unbound" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_is_unbound_for_local_projects() {
        assert_eq!(workspace_scope()["scope"], "unbound");
    }
}
