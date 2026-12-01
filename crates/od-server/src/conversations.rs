//! `GET /api/projects/:id/conversations` 的读模型。
//!
//! SQL 直接照抄上游 `db.ts` 的 `listConversations`：四段 CTE（项目会话、
//! 每会话最后一条带运行状态的助手消息、消息计数、终态运行总时长）加上
//! `terminalRunDurationSql` 的时长表达式。抄 SQL 而不是「用 Rust 重写一遍
//! 同样的意思」，是因为这个查询的语义全在细节里（窗口函数排序、时长回退到
//! `events_json` 里最后一条 `usage`），重写必然走样。

use rusqlite::{Connection, params};
use serde::Serialize;

/// 上游 `terminalRunDurationSql('m')`。
const TERMINAL_RUN_DURATION_SQL: &str = r"CASE
            WHEN m.started_at IS NOT NULL AND m.ended_at IS NOT NULL THEN
              CASE
                WHEN CAST(m.ended_at AS INTEGER) >= CAST(m.started_at AS INTEGER)
                  THEN CAST(m.ended_at AS INTEGER) - CAST(m.started_at AS INTEGER)
                ELSE 0
              END
            ELSE (
              SELECT CASE
                       WHEN json_extract(usage_event.value, '$.durationMs') >= 0
                         THEN json_extract(usage_event.value, '$.durationMs')
                       ELSE 0
                     END
                FROM json_each(
                  CASE
                    WHEN json_valid(m.events_json) AND json_type(m.events_json) = 'array'
                      THEN m.events_json
                    ELSE '[]'
                  END
                ) AS usage_event
               WHERE usage_event.type = 'object'
                 AND json_extract(usage_event.value, '$.kind') = 'usage'
                 AND json_type(usage_event.value, '$.durationMs') IN ('integer', 'real')
               ORDER BY CAST(usage_event.key AS INTEGER) DESC
               LIMIT 1
            )
          END";

/// 会话里最后一次运行的摘要。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestRun {
    /// 运行状态。
    pub status: String,
    /// 开始时间。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// 结束时间。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<i64>,
    /// 时长；时间戳缺失时回退到 `events_json` 里最后一条 `usage`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

/// 会话摘要。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRow {
    /// 标识。
    pub id: String,
    /// 所属项目。
    pub project_id: String,
    /// 标题。
    pub title: Option<String>,
    /// 会话模式，未知值一律回落 `design`。
    pub session_mode: String,
    /// 消息条数。
    pub message_count: i64,
    /// 创建时间。
    pub created_at: i64,
    /// 更新时间。
    pub updated_at: i64,
    /// 终态运行总时长。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_duration_ms: Option<f64>,
    /// 最后一次运行。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_run: Option<LatestRun>,
}

/// 上游 `normalizeConversationSessionMode`。
pub fn normalize_session_mode(value: Option<&str>) -> &'static str {
    match value {
        Some("chat") => "chat",
        Some("plan") => "plan",
        _ => "design",
    }
}

/// 上游 `latestUsageDurationMs`：取最后一条带 `durationMs` 的 `usage` 事件。
pub fn latest_usage_duration_ms(events_json: Option<&str>) -> Option<f64> {
    let raw = events_json?;
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let items = value.as_array()?;
    items.iter().rev().find_map(|item| {
        if item.get("kind").and_then(|kind| kind.as_str()) != Some("usage") {
            return None;
        }
        item.get("durationMs").and_then(serde_json::Value::as_f64)
    })
}

/// 上游 `conversationRunSummaryFromRow`。
fn run_summary(
    status: Option<String>,
    started_at: Option<f64>,
    ended_at: Option<f64>,
    events_json: Option<&str>,
) -> Option<LatestRun> {
    let status = status?;
    let duration = match (started_at, ended_at) {
        (Some(start), Some(end)) => Some(f64::max(0.0, end - start)),
        _ => latest_usage_duration_ms(events_json),
    };
    Some(LatestRun {
        status,
        started_at: started_at.map(|value| value as i64),
        ended_at: ended_at.map(|value| value as i64),
        duration_ms: duration,
    })
}

/// 列出某个项目的会话，最近更新的在前。
pub fn list_conversations(
    connection: &Connection,
    project_id: &str,
) -> Result<Vec<ConversationRow>, rusqlite::Error> {
    let sql = format!(
        "WITH project_conversations AS (
            SELECT id, project_id AS projectId, title, session_mode AS sessionMode,
                   created_at AS createdAt, updated_at AS updatedAt
             FROM conversations
             WHERE project_id = ?1
               AND id NOT LIKE 'comment-anchor-%'
          ),
          latest_runs AS (
            SELECT conversation_id AS conversationId,
                   run_status AS latestRunStatus,
                   started_at AS latestRunStartedAt,
                   ended_at AS latestRunEndedAt,
                   id AS latestRunMessageId,
                   events_json AS latestRunEventsJson
              FROM (
                SELECT m.conversation_id,
                       m.run_status,
                       m.started_at,
                       m.ended_at,
                       m.id,
                       m.events_json,
                       ROW_NUMBER() OVER (
                         PARTITION BY m.conversation_id
                         ORDER BY m.position DESC
                       ) AS rn
                  FROM messages m
                  JOIN project_conversations c ON c.id = m.conversation_id
                 WHERE m.role = 'assistant'
                   AND m.run_status IS NOT NULL
              )
             WHERE rn = 1
          ),
          message_counts AS (
            SELECT m.conversation_id AS conversationId,
                   COUNT(*) AS messageCount
              FROM messages m
              JOIN project_conversations c ON c.id = m.conversation_id
             GROUP BY m.conversation_id
          ),
          total_run_durations AS (
            SELECT m.conversation_id AS conversationId,
                   SUM({TERMINAL_RUN_DURATION_SQL}) AS totalDurationMs
              FROM messages m
              JOIN project_conversations c ON c.id = m.conversation_id
             WHERE m.role = 'assistant'
               AND m.run_status IN ('succeeded', 'failed', 'canceled')
             GROUP BY m.conversation_id
          )
          SELECT c.id, c.projectId, c.title, c.sessionMode, c.createdAt, c.updatedAt,
                 COALESCE(mc.messageCount, 0) AS messageCount,
                 lr.latestRunStatus, lr.latestRunStartedAt,
                 lr.latestRunEndedAt, lr.latestRunEventsJson,
                 trd.totalDurationMs
            FROM project_conversations c
            LEFT JOIN latest_runs lr ON lr.conversationId = c.id
            LEFT JOIN message_counts mc ON mc.conversationId = c.id
            LEFT JOIN total_run_durations trd ON trd.conversationId = c.id
           ORDER BY c.updatedAt DESC"
    );

    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![project_id], |row| {
        let session_mode: Option<String> = row.get(3)?;
        let started: Option<f64> = row.get(8)?;
        let ended: Option<f64> = row.get(9)?;
        let events: Option<String> = row.get(10)?;
        let latest_run = run_summary(row.get(7)?, started, ended, events.as_deref());
        Ok(ConversationRow {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            session_mode: normalize_session_mode(session_mode.as_deref()).to_string(),
            message_count: row.get::<_, i64>(6)?,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
            total_duration_ms: row.get::<_, Option<f64>>(11)?,
            latest_run,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = "
        CREATE TABLE conversations (
          id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          title TEXT,
          session_mode TEXT NOT NULL DEFAULT 'design',
          created_at INTEGER NOT NULL,
          updated_at INTEGER NOT NULL
        );
        CREATE TABLE messages (
          id TEXT PRIMARY KEY,
          conversation_id TEXT NOT NULL,
          role TEXT NOT NULL,
          content TEXT NOT NULL,
          events_json TEXT,
          run_status TEXT,
          started_at INTEGER,
          ended_at INTEGER,
          position INTEGER NOT NULL DEFAULT 0
        );
    ";

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection.execute_batch(SCHEMA).expect("建表");
        connection
            .execute_batch(
                "INSERT INTO conversations VALUES ('c1', 'p1', 'first', 'chat', 0, 10);
                 INSERT INTO conversations VALUES ('c2', 'p1', 'second', 'weird', 0, 20);
                 INSERT INTO conversations VALUES ('comment-anchor-1', 'p1', 'x', 'design', 0, 30);",
            )
            .expect("会话");
        connection
    }

    #[test]
    fn lists_conversations_newest_first_and_hides_comment_anchors() {
        let connection = connection();
        let rows = list_conversations(&connection, "p1").expect("查询");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "c2");
        assert_eq!(rows[1].id, "c1");
        // 未知会话模式回落 design。
        assert_eq!(rows[0].session_mode, "design");
        assert_eq!(rows[1].session_mode, "chat");
    }

    #[test]
    fn message_count_and_latest_run_come_from_assistant_rows() {
        let connection = connection();
        connection
            .execute_batch(
                "INSERT INTO messages VALUES ('m1', 'c1', 'user', 'hi', NULL, NULL, NULL, NULL, 1);
                 INSERT INTO messages VALUES ('m2', 'c1', 'assistant', 'a', NULL, 'succeeded', 100, 250, 2);
                 INSERT INTO messages VALUES ('m3', 'c1', 'assistant', 'b', NULL, NULL, NULL, NULL, 3);",
            )
            .expect("消息");
        let rows = list_conversations(&connection, "p1").expect("查询");
        let first = rows.iter().find(|row| row.id == "c1").expect("有 c1");
        assert_eq!(first.message_count, 3);
        let run = first.latest_run.clone().expect("有运行摘要");
        assert_eq!(run.status, "succeeded");
        assert_eq!(run.duration_ms, Some(150.0));
        assert_eq!(first.total_duration_ms, Some(150.0));
    }

    #[test]
    fn duration_falls_back_to_usage_event() {
        let connection = connection();
        connection
            .execute_batch(
                r#"INSERT INTO messages (id, conversation_id, role, content, events_json, run_status, position)
                   VALUES ('m1', 'c1', 'assistant', 'a',
                           '[{"kind":"text"},{"kind":"usage","durationMs":42}]',
                           'succeeded', 1);"#,
            )
            .expect("消息");
        let rows = list_conversations(&connection, "p1").expect("查询");
        let first = rows.iter().find(|row| row.id == "c1").expect("有 c1");
        assert_eq!(first.latest_run.as_ref().unwrap().duration_ms, Some(42.0));
    }

    #[test]
    fn malformed_events_json_does_not_break_the_query() {
        let connection = connection();
        connection
            .execute_batch(
                "INSERT INTO messages (id, conversation_id, role, content, events_json, run_status, position)
                 VALUES ('m1', 'c1', 'assistant', 'a', 'not json', 'succeeded', 1);",
            )
            .expect("消息");
        let rows = list_conversations(&connection, "p1").expect("查询");
        let first = rows.iter().find(|row| row.id == "c1").expect("有 c1");
        // 没有可用时长就不带这个字段，而不是塞 0。
        assert_eq!(first.latest_run.as_ref().unwrap().duration_ms, None);
    }
}
