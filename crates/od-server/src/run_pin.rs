//! `POST /api/runs` 的消息行绑定（pinning）。
//!
//! **为什么需要这一层**：前端在建 run 之前就把本轮的两条消息写进了本地状态，
//! 并把它们的 id 一起发过来（`userMessageId` / `assistantMessageId`）。服务端如果
//! 自己再造 id 插行，一轮就会在库里留下两套记录——界面上表现为「用户输入显示两次、
//! agent 回答下面又多出一条助手」。2026-12-03 的会话 `552a00f9…` 就是这么坏的。
//!
//! 上游（`apps/daemon/src/routes/runs.ts:2107-2290`）的规则：
//! * 先校验两个 id（非法 400、角色/会话不符 409、两者相同 400、已绑定活跃 run 409）；
//! * 校验通过就**认领**这两行（user 行先，assistant 行后），不新建；
//! * 只有客户端没给 id 时（MCP / headless 调用）才由服务端生成并 seed。
//!
//! 这里的错误顺序照抄上游：`userMessageId` → `assistantMessageId` → 两者相同。

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

/// 一轮运行要绑定到哪两行消息。
#[derive(Debug, Clone, PartialEq)]
pub struct RunPin {
    /// 本轮用户消息 id。`None` 表示客户端没给，需要服务端生成。
    pub user_message_id: Option<String>,
    /// 本轮助手消息 id。客户端没给时生成。
    pub assistant_message_id: String,
}

/// 绑定失败的原因：每条对应上游一个 status + code + message。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinError {
    /// `userMessageId` 不是合法 id。
    BadUserMessageId,
    /// 该 id 已存在但不是 user 行。
    UserMessageRole,
    /// 该 id 属于别的会话。
    UserMessageConversation,
    /// `assistantMessageId` 不是合法 id。
    BadAssistantMessageId,
    /// 两个 id 相同。
    SameMessageIds,
    /// 该 id 已存在但不是 assistant 行。
    AssistantMessageRole,
    /// 该 id 属于别的会话。
    AssistantMessageConversation,
    /// 该 assistant 行已绑定另一个活跃 run。
    AssistantAlreadyRunning,
}

impl PinError {
    /// HTTP 状态码。
    pub fn status(self) -> u16 {
        match self {
            PinError::BadUserMessageId
            | PinError::BadAssistantMessageId
            | PinError::SameMessageIds => 400,
            _ => 409,
        }
    }

    /// 错误码（前端按它分类，不能改）。
    pub fn code(self) -> &'static str {
        match self {
            PinError::BadUserMessageId | PinError::BadAssistantMessageId | PinError::SameMessageIds => {
                "BAD_REQUEST"
            }
            PinError::UserMessageRole => "INVALID_USER_MESSAGE",
            PinError::AssistantMessageRole => "INVALID_ASSISTANT_MESSAGE",
            PinError::UserMessageConversation | PinError::AssistantMessageConversation => {
                "IDEMPOTENCY_CONFLICT"
            }
            PinError::AssistantAlreadyRunning => "RUN_IN_PROGRESS",
        }
    }

    /// 错误文案（逐字照抄上游，replay 逐字节比对）。
    pub fn message(self) -> &'static str {
        match self {
            PinError::BadUserMessageId => "userMessageId is invalid",
            PinError::UserMessageRole => "userMessageId must reference a user message",
            PinError::UserMessageConversation => "userMessageId belongs to a different conversation",
            PinError::BadAssistantMessageId => "assistantMessageId is invalid",
            PinError::SameMessageIds => "userMessageId and assistantMessageId must be distinct",
            PinError::AssistantMessageRole => "assistantMessageId must reference an assistant message",
            PinError::AssistantMessageConversation => {
                "assistantMessageId belongs to a different conversation"
            }
            PinError::AssistantAlreadyRunning => {
                "assistantMessageId is already bound to an active run"
            }
        }
    }
}

/// 上游 `isSafeId`（`apps/daemon/src/projects.ts:1600`）。
///
/// 非空、不超过 128 字符、不是纯点、只含 `A-Za-z0-9._-`。纯点要单独挡：
/// `..` 拼进路径就是目录穿越。
pub fn is_safe_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 128 || id.chars().all(|ch| ch == '.') {
        return false;
    }
    id.chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// 一行消息的身份（校验用）。
struct ExistingRow {
    role: String,
    conversation_id: String,
    run_id: Option<String>,
    run_status: Option<String>,
}

/// 查一行消息的 role / 会话 / run 绑定。
fn existing_row(connection: &Connection, id: &str) -> Option<ExistingRow> {
    connection
        .query_row(
            "SELECT role, conversation_id, run_id, run_status FROM messages WHERE id = ?1",
            params![id],
            |row| {
                Ok(ExistingRow {
                    role: row.get(0)?,
                    conversation_id: row.get(1)?,
                    run_id: row.get(2)?,
                    run_status: row.get(3)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
}

/// 解析并校验本轮要绑定的两条消息。
///
/// `generated_assistant_id`：客户端没给 `assistantMessageId` 时用的服务端 id
/// （上游在这条分支上是 `randomUUID()`，我们用调用方给的唯一值）。
pub fn resolve(
    connection: &Connection,
    body: &Value,
    conversation_id: &str,
    generated_assistant_id: &str,
) -> Result<RunPin, PinError> {
    let client_user = body
        .get("userMessageId")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    let client_assistant = body
        .get("assistantMessageId")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());

    if let Some(id) = client_user {
        if !is_safe_id(id) {
            return Err(PinError::BadUserMessageId);
        }
        if let Some(row) = existing_row(connection, id) {
            if row.role != "user" {
                return Err(PinError::UserMessageRole);
            }
            if row.conversation_id != conversation_id {
                return Err(PinError::UserMessageConversation);
            }
        }
    }

    if let Some(id) = client_assistant {
        if !is_safe_id(id) {
            return Err(PinError::BadAssistantMessageId);
        }
    }

    if let (Some(user), Some(assistant)) = (client_user, client_assistant)
        && user == assistant
    {
        return Err(PinError::SameMessageIds);
    }

    if let Some(id) = client_assistant {
        if let Some(row) = existing_row(connection, id) {
            if row.role != "assistant" {
                return Err(PinError::AssistantMessageRole);
            }
            if row.conversation_id != conversation_id {
                return Err(PinError::AssistantMessageConversation);
            }
            // 只有「绑定的是别的 run 且那个 run 还活着」才算冲突；同一 run 重放不受影响。
            let active = matches!(row.run_status.as_deref(), Some("queued") | Some("running"));
            if active && row.run_id.is_some() {
                return Err(PinError::AssistantAlreadyRunning);
            }
        }
    }

    Ok(RunPin {
        user_message_id: client_user.map(str::to_string),
        assistant_message_id: client_assistant
            .map(str::to_string)
            .unwrap_or_else(|| generated_assistant_id.to_string()),
    })
}

/// 认领用户行：有 id 就按 id upsert（不动 position），没有就新建。
///
/// 返回最终的行 id。正文用本轮的 `currentPrompt`——上游同一条分支
/// （`promptForUserMessage`）也是取它，而不是整段 transcript。
pub fn claim_user_message(
    connection: &Connection,
    conversation_id: &str,
    pin: &RunPin,
    content: &str,
    session_mode: Option<&str>,
    now_ms: i64,
) -> Result<String, rusqlite::Error> {
    let body = json!({
        "role": "user",
        "content": content,
        "sessionMode": session_mode,
    });
    match pin.user_message_id.as_deref() {
        Some(id) => {
            crate::messages::upsert_message(connection, conversation_id, id, &body, now_ms)?;
            Ok(id.to_string())
        }
        None => crate::messages::insert_message(
            connection,
            &crate::messages::NewMessage {
                id: None,
                conversation_id: conversation_id.to_string(),
                role: "user".to_string(),
                content: content.to_string(),
                run_status: None,
                started_at: None,
                ended_at: None,
                events_json: None,
                produced_files_json: None,
            },
            now_ms,
        ),
    }
}

/// 认领助手行：写入 `run_id` + `run_status = running` + `started_at`，正文先留空。
pub fn claim_assistant_message(
    connection: &Connection,
    conversation_id: &str,
    pin: &RunPin,
    run_id: &str,
    started_at: i64,
) -> Result<(), rusqlite::Error> {
    // `insertIfAbsent` 的语义：客户端可能还没把自己的占位行 PUT 上来，
    // 这里先建出来（role/content 固定），后续客户端的 PUT 会就地更新。
    let body = json!({
        "role": "assistant",
        "content": "",
        "runId": run_id,
        "runStatus": "running",
        "startedAt": started_at,
    });
    crate::messages::upsert_message(
        connection,
        conversation_id,
        &pin.assistant_message_id,
        &body,
        started_at,
    )?;
    Ok(())
}

/// 收尾：把本轮结果写回**同一个**助手行（不再新建）。
#[allow(clippy::too_many_arguments)]
pub fn finalize_assistant_message(
    connection: &Connection,
    conversation_id: &str,
    pin: &RunPin,
    status: &str,
    content: &str,
    events_json: Option<&str>,
    produced_files: Option<&Value>,
    started_at: i64,
    ended_at: i64,
) -> Result<(), rusqlite::Error> {
    let body = json!({
        "role": "assistant",
        "content": content,
        "runStatus": status,
        "eventsJson": events_json,
        "producedFiles": produced_files,
        "startedAt": started_at,
        "endedAt": ended_at,
    });
    crate::messages::upsert_message(
        connection,
        conversation_id,
        &pin.assistant_message_id,
        &body,
        ended_at,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// 建一张最小的 messages 表：只保留本模块读写的列。
    fn memory_db() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE messages (
                   id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL, role TEXT NOT NULL,
                   content TEXT NOT NULL DEFAULT '', run_id TEXT, run_status TEXT,
                   events_json TEXT, produced_files_json TEXT, session_mode TEXT,
                   position INTEGER NOT NULL, created_at INTEGER NOT NULL,
                   started_at INTEGER, ended_at INTEGER);",
            )
            .expect("建表");
        connection
    }

    fn row(connection: &Connection, id: &str, role: &str, conversation: &str, run: Option<&str>, status: Option<&str>) {
        connection
            .execute(
                "INSERT INTO messages (id, conversation_id, role, content, run_id, run_status, position, created_at)
                 VALUES (?1, ?2, ?3, '', ?4, ?5, 0, 1)",
                params![id, conversation, role, run, status],
            )
            .expect("插行");
    }

    #[test]
    fn safe_id_matches_upstream_rules() {
        assert!(is_safe_id("abc-123_x.y"));
        assert!(!is_safe_id(""));
        assert!(!is_safe_id(".."));
        assert!(!is_safe_id("bad id"));
        assert!(!is_safe_id(&"a".repeat(129)));
    }

    #[test]
    fn invalid_user_id_is_rejected_before_assistant() {
        let connection = memory_db();
        let body = json!({"userMessageId": "bad id", "assistantMessageId": "ok"});
        assert_eq!(
            resolve(&connection, &body, "c1", "gen"),
            Err(PinError::BadUserMessageId)
        );
    }

    #[test]
    fn same_ids_are_rejected() {
        let connection = memory_db();
        let body = json!({"userMessageId": "m1", "assistantMessageId": "m1"});
        assert_eq!(
            resolve(&connection, &body, "c1", "gen"),
            Err(PinError::SameMessageIds)
        );
    }

    #[test]
    fn assistant_id_pointing_at_user_row_is_rejected() {
        let connection = memory_db();
        row(&connection, "u1", "user", "c1", None, None);
        let body = json!({"assistantMessageId": "u1"});
        assert_eq!(
            resolve(&connection, &body, "c1", "gen"),
            Err(PinError::AssistantMessageRole)
        );
    }

    #[test]
    fn assistant_bound_to_live_run_is_rejected() {
        let connection = memory_db();
        row(&connection, "a1", "assistant", "c1", Some("run-1"), Some("running"));
        let body = json!({"assistantMessageId": "a1"});
        assert_eq!(
            resolve(&connection, &body, "c1", "gen"),
            Err(PinError::AssistantAlreadyRunning)
        );
    }

    #[test]
    fn missing_assistant_id_falls_back_to_generated() {
        let connection = memory_db();
        let pin = resolve(&connection, &json!({}), "c1", "gen-1").expect("应通过");
        assert_eq!(pin.assistant_message_id, "gen-1");
        assert_eq!(pin.user_message_id, None);
    }
}
