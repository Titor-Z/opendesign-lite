//! `messages` 表：写入与读取。
//!
//! SELECT 的列与顺序照抄上游 `db.ts` 的 `listMessagesUnobserved`——字段名、可空性、
//! 排序（`position ASC`）都一样，前端因此在两种实现之间看不出差别。
//!
//! 写入侧要注意的一点：**落库前必须剥掉 `<od-done>`**
//! （`od_verify::done_marker::strip_done_markers`）。流里保留标记是为了让前端读回合
//! 边界，但持久化的正文不能带协议原文，否则复制、导出、旧渲染路径都会把它暴露出去。

use rusqlite::{Connection, params};
use serde::Serialize;

/// 一条消息。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRow {
    /// 标识。
    pub id: String,
    /// 角色：`user` / `assistant` / `system`。
    pub role: String,
    /// 正文。
    pub content: String,
    /// agent 标识。
    pub agent_id: Option<String>,
    /// agent 名称。
    pub agent_name: Option<String>,
    /// 运行标识。
    pub run_id: Option<String>,
    /// 运行状态。
    pub run_status: Option<String>,
    /// 结果投递状态。
    pub result_delivery_state: Option<String>,
    /// 最后一条运行事件标识。
    pub last_run_event_id: Option<String>,
    /// 事件日志（JSON 字符串，与上游一致保持原样）。
    pub events_json: Option<String>,
    /// 附件。
    pub attachments_json: Option<String>,
    /// 评论附件。
    pub comment_attachments_json: Option<String>,
    /// 产物文件。
    pub produced_files_json: Option<String>,
    /// 追踪对象文件。
    pub trace_object_files_json: Option<String>,
    /// 反馈。
    pub feedback_json: Option<String>,
    /// 本轮之前的文件名。
    pub pre_turn_file_names_json: Option<String>,
    /// 会话模式。
    pub session_mode: Option<String>,
    /// 运行上下文。
    pub run_context_json: Option<String>,
    /// 任务分析。
    pub task_analytics_json: Option<String>,
    /// 生效插件快照。
    pub applied_plugin_snapshot_json: Option<String>,
    /// 分叉去向。
    pub forked_into_json: Option<String>,
    /// 取消来源。
    pub cancel_origin: Option<String>,
    /// 创建时间。
    pub created_at: i64,
    /// 开始时间。
    pub started_at: Option<i64>,
    /// 结束时间。
    pub ended_at: Option<i64>,
    /// 排序位置。
    pub position: i64,
}

/// 插入一条消息所需的最小信息。
#[derive(Debug, Clone)]
pub struct NewMessage {
    /// 标识；`None` 时自动生成。
    pub id: Option<String>,
    /// 会话标识。
    pub conversation_id: String,
    /// 角色。
    pub role: String,
    /// 正文（调用方负责先剥掉协议标记）。
    pub content: String,
    /// 运行状态。
    pub run_status: Option<String>,
    /// 开始时间。
    pub started_at: Option<i64>,
    /// 结束时间。
    pub ended_at: Option<i64>,
}

const COLS: &str = "id, role, content, agent_id, agent_name,
              run_id, run_status,
              result_delivery_state,
              last_run_event_id,
              events_json,
              attachments_json,
              comment_attachments_json,
              produced_files_json,
              trace_object_files_json,
              feedback_json,
              pre_turn_file_names_json,
              session_mode,
              run_context_json,
              task_analytics_json,
              applied_plugin_snapshot_json,
              forked_into_json,
              cancel_origin,
              created_at, started_at, ended_at,
              position";

fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageRow> {
    Ok(MessageRow {
        id: row.get(0)?,
        role: row.get(1)?,
        content: row.get(2)?,
        agent_id: row.get(3)?,
        agent_name: row.get(4)?,
        run_id: row.get(5)?,
        run_status: row.get(6)?,
        result_delivery_state: row.get(7)?,
        last_run_event_id: row.get(8)?,
        events_json: row.get(9)?,
        attachments_json: row.get(10)?,
        comment_attachments_json: row.get(11)?,
        produced_files_json: row.get(12)?,
        trace_object_files_json: row.get(13)?,
        feedback_json: row.get(14)?,
        pre_turn_file_names_json: row.get(15)?,
        session_mode: row.get(16)?,
        run_context_json: row.get(17)?,
        task_analytics_json: row.get(18)?,
        applied_plugin_snapshot_json: row.get(19)?,
        forked_into_json: row.get(20)?,
        cancel_origin: row.get(21)?,
        created_at: row.get(22)?,
        started_at: row.get(23)?,
        ended_at: row.get(24)?,
        position: row.get(25)?,
    })
}

/// 列出某会话的全部消息，按 `position` 升序。
pub fn list_messages(
    connection: &Connection,
    conversation_id: &str,
) -> Result<Vec<MessageRow>, rusqlite::Error> {
    let sql =
        format!("SELECT {COLS} FROM messages WHERE conversation_id = ?1 ORDER BY position ASC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map(params![conversation_id], row_from)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// 下一条消息的位置（空会话从 0 开始）。
pub fn next_position(
    connection: &Connection,
    conversation_id: &str,
) -> Result<i64, rusqlite::Error> {
    connection.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM messages WHERE conversation_id = ?1",
        params![conversation_id],
        |row| row.get(0),
    )
}

/// 插入一条消息，返回它的 id。
///
/// 标识用「位置 + 时间戳」拼：本地单用户场景下足够唯一，也便于读日志时对号。
pub fn insert_message(
    connection: &Connection,
    message: &NewMessage,
    now_ms: i64,
) -> Result<String, rusqlite::Error> {
    let position = next_position(connection, &message.conversation_id)?;
    let id = message
        .id
        .clone()
        .unwrap_or_else(|| format!("{}-{}-{}", message.conversation_id, position, now_ms));
    connection.execute(
        "INSERT INTO messages
           (id, conversation_id, role, content, run_status, started_at, ended_at,
            created_at, position)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            message.conversation_id,
            message.role,
            message.content,
            message.run_status,
            message.started_at,
            message.ended_at,
            now_ms,
            position,
        ],
    )?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_init::init_database;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        init_database(&connection).expect("初始化");
        connection
            .execute(
                "INSERT INTO projects (id, name, created_at, updated_at) VALUES ('p1', 'x', 0, 0)",
                [],
            )
            .expect("项目");
        connection
            .execute(
                "INSERT INTO conversations (id, project_id, title, session_mode, created_at, updated_at)
                 VALUES ('c1', 'p1', 't', 'design', 0, 0)",
                [],
            )
            .expect("会话");
        connection
    }

    fn message(role: &str, content: &str) -> NewMessage {
        NewMessage {
            id: None,
            conversation_id: "c1".to_string(),
            role: role.to_string(),
            content: content.to_string(),
            run_status: None,
            started_at: None,
            ended_at: None,
        }
    }

    #[test]
    fn insert_then_list_round_trips_in_position_order() {
        let connection = connection();
        insert_message(&connection, &message("user", "hi"), 10).expect("插入");
        insert_message(&connection, &message("assistant", "hello"), 20).expect("插入");
        let rows = list_messages(&connection, "c1").expect("查询");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].role, "user");
        assert_eq!(rows[1].role, "assistant");
        assert_eq!(rows[0].position, 0);
        assert_eq!(rows[1].position, 1);
        assert_eq!(rows[1].content, "hello");
    }

    #[test]
    fn positions_continue_after_existing_rows() {
        let connection = connection();
        insert_message(&connection, &message("user", "a"), 1).expect("插入");
        assert_eq!(next_position(&connection, "c1").expect("位置"), 1);
        let id = insert_message(&connection, &message("assistant", "b"), 2).expect("插入");
        assert!(id.starts_with("c1-1-"));
        assert_eq!(next_position(&connection, "c1").expect("位置"), 2);
    }

    #[test]
    fn empty_conversation_lists_nothing() {
        let connection = connection();
        assert!(list_messages(&connection, "c1").expect("查询").is_empty());
        assert_eq!(next_position(&connection, "c1").expect("位置"), 0);
    }

    #[test]
    fn run_status_and_timestamps_persist() {
        let connection = connection();
        let mut row = message("assistant", "done");
        row.run_status = Some("succeeded".to_string());
        row.started_at = Some(100);
        row.ended_at = Some(250);
        insert_message(&connection, &row, 300).expect("插入");
        let stored = list_messages(&connection, "c1").expect("查询").remove(0);
        assert_eq!(stored.run_status.as_deref(), Some("succeeded"));
        assert_eq!(stored.started_at, Some(100));
        assert_eq!(stored.ended_at, Some(250));
    }
}
