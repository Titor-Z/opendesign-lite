//! 「用户此刻在看什么」软信道（对应上游 `apps/daemon/src/routes/active-context.ts`）。
//!
//! 前端每次路由变化就 `POST /api/active` 报一次项目/文件，MCP 面再 `GET /api/active`
//! 读它——这样另一个仓库里的编程助手不用用户报 id 也能知道"我开着的那个设计"。
//!
//! 三个必须对齐的细节：
//! 1. **只在内存**：守护进程重启即清空，上游同此；
//! 2. **5 分钟过期**：`ACTIVE_CONTEXT_TTL_MS`，读取时发现过期就顺手清掉；
//! 3. **两种回答形状**：无前台时只有 `{"active":false}`，有前台时才带全字段
//!    （`projectName` 从库里现查，文件名为空时回 `null`）。
//!
//! 真值来源：`rust-anything app record` 录的 `active-get`（`{"active":false}`）。

use serde_json::{Value, json};

/// 过期间隔：与上游 `ACTIVE_CONTEXT_TTL_MS` 一致（5 分钟）。
pub const ACTIVE_CONTEXT_TTL_MS: u64 = 5 * 60 * 1000;

/// 一条前台记记。
#[derive(Clone, Debug)]
pub struct ActiveContext {
    /// 项目 id。
    pub project_id: String,
    /// 当前打开的文件（相对路径），没开文件时为 None。
    pub file_name: Option<String>,
    /// 记录时刻（毫秒时间戳）。
    pub ts: u64,
}

impl ActiveContext {
    /// 当前毫秒时间戳。
    pub fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_millis() as u64)
            .unwrap_or(0)
    }

    /// 是否已过期（上游在读取时判定）。
    pub fn expired(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.ts) > ACTIVE_CONTEXT_TTL_MS
    }
}

/// `POST /api/active` 的解析结果。
pub enum ActiveCommand {
    /// `{active:false}`：清除。
    Clear,
    /// 设置前台项目（`file_name` 为空串时归一成 None）。
    Set {
        project_id: String,
        file_name: Option<String>,
    },
}

/// 解析请求体。返回 Err 时是对上游 `BAD_REQUEST` 的复刻。
pub fn parse_command(body: &Value) -> Result<ActiveCommand, String> {
    if body.get("active").and_then(Value::as_bool) == Some(false) {
        return Ok(ActiveCommand::Clear);
    }
    let project_id = body
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if project_id.is_empty() {
        return Err("projectId is required".to_string());
    }
    let file_name = body
        .get("fileName")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(ActiveCommand::Set {
        project_id,
        file_name,
    })
}

/// `POST /api/active` 的响应体（上游 `PostActiveOutput`）。
pub fn post_body(command: &ActiveCommand) -> Value {
    match command {
        ActiveCommand::Clear => json!({ "active": false }),
        ActiveCommand::Set {
            project_id,
            file_name,
        } => json!({
            "active": true,
            "projectId": project_id,
            "fileName": file_name,
            "ts": ActiveContext::now_ms(),
        }),
    }
}

/// `GET /api/active` 的响应体。`project_name` 由调用方从库里查好传进来。
pub fn get_body(
    current: Option<&ActiveContext>,
    project_name: Option<String>,
    now_ms: u64,
) -> Value {
    let Some(context) = current else {
        return json!({ "active": false });
    };
    if context.expired(now_ms) {
        return json!({ "active": false });
    }
    json!({
        "active": true,
        "projectId": context.project_id,
        "projectName": project_name,
        "fileName": context.file_name,
        "ts": context.ts,
        "ageMs": now_ms.saturating_sub(context.ts),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 无前台时只有 active:false 一个键（与录制真值一致）。
    #[test]
    fn get_without_context_is_single_key() {
        assert_eq!(get_body(None, None, 1000), json!({ "active": false }));
    }

    /// 过期记录要回 active:false，而不是带着旧数据。
    #[test]
    fn get_after_ttl_reports_inactive() {
        let context = ActiveContext {
            project_id: "p1".into(),
            file_name: Some("index.html".into()),
            ts: 1_000,
        };
        let expired = get_body(Some(&context), Some("Journey".into()), 1_000 + ACTIVE_CONTEXT_TTL_MS + 1);
        assert_eq!(expired, json!({ "active": false }));
    }

    /// 有前台时字段齐全，ageMs 是只读派生值。
    #[test]
    fn get_with_context_reports_full_shape() {
        let context = ActiveContext {
            project_id: "p1".into(),
            file_name: None,
            ts: 2_000,
        };
        let body = get_body(Some(&context), Some("Journey".into()), 2_500);
        assert_eq!(body["active"], json!(true));
        assert_eq!(body["projectId"], json!("p1"));
        assert_eq!(body["projectName"], json!("Journey"));
        assert_eq!(body["fileName"], Value::Null);
        assert_eq!(body["ageMs"], json!(500));
    }

    /// `{active:false}` 优先于 projectId：上游先判 clear 分支。
    #[test]
    fn parse_prefers_clear_flag() {
        let parsed = parse_command(&json!({ "active": false, "projectId": "p1" })).unwrap();
        assert!(matches!(parsed, ActiveCommand::Clear));
    }

    /// 缺 projectId 是 400，不是静默接受。
    #[test]
    fn parse_requires_project_id() {
        assert!(parse_command(&json!({ "fileName": "a.html" })).is_err());
    }
}
