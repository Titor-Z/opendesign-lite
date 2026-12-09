//! 评论已读状态：`GET/PUT /api/projects/:id/comments/read`。
//!
//! 移植上游 `routes/project/comments.ts` 的两个 handler 与 `db.ts` 里的四个存储函数。
//!
//! 语义要点（都是从上游源码读出来的，不是猜的）：
//!
//! * 已读状态分两级：**文件级**（逐条评论 ID，存在 `project_comment_seen`）与
//!   **项目级**（毫秒时间戳，存在 `project_comment_read_state`）。
//! * `viewer_scope` 在有工作区身份时是 `<workspaceId>:<memberId>`，单机本地恒为 `"local"`。
//! * 文件级状态**不从时间戳推断**：只认 `project_comment_seen` 里真实存在的行，
//!   且要联查 `preview_comments` 确认这条评论仍属于该文件（评论删了就不再算已读）。
//! * 项目级只写前不写后（`MAX(last_read_at, excluded)`），且客户端未来时间会被压到 `now`——
//!   否则「未来某一刻」会把之后到达的评论永久标成已读。
//! * 项目不存在时回**字符串**错误 `{"error":"project not found"}`，与 `/files` 系列的
//!   对象形状不同，照录制抄。

use rusqlite::{Connection, params};
use serde_json::{Value, json};

/// 单机本地环境的观察者作用域。
pub const LOCAL_VIEWER_SCOPE: &str = "local";

/// 文件级已读状态。
pub fn file_state(
    connection: &Connection,
    project_id: &str,
    viewer_scope: &str,
    file_path: &str,
) -> Result<Value, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT s.comment_id
           FROM project_comment_seen s
           JOIN preview_comments c
             ON c.id = s.comment_id AND c.project_id = s.project_id
          WHERE s.project_id = ?1 AND s.viewer_scope = ?2 AND c.file_path = ?3",
    )?;
    let seen: Vec<String> = statement
        .query_map(params![project_id, viewer_scope, file_path], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "projectId": project_id,
        "filePath": file_path,
        "seenCommentIds": seen,
    }))
}

/// 项目级已读状态：没标记时只有 `projectId`，有标记才多 `lastReadAt`。
pub fn project_state(
    connection: &Connection,
    project_id: &str,
    viewer_scope: &str,
) -> Result<Value, rusqlite::Error> {
    let stored: Option<i64> = connection
        .query_row(
            "SELECT last_read_at FROM project_comment_read_state
              WHERE project_id = ?1 AND viewer_scope = ?2",
            params![project_id, viewer_scope],
            |row| row.get(0),
        )
        .ok();
    Ok(match stored {
        Some(last_read_at) => json!({ "projectId": project_id, "lastReadAt": last_read_at }),
        None => json!({ "projectId": project_id }),
    })
}

/// 标记一批评论为已读。
///
/// `INSERT OR IGNORE ... SELECT` 是上游的写法：只有「评论确实存在且属于该文件」
/// 的 ID 才会落库，伪造的 ID 被静默忽略。返回更新后的文件级状态。
pub fn mark_file_seen(
    connection: &Connection,
    project_id: &str,
    viewer_scope: &str,
    file_path: &str,
    comment_ids: &[String],
) -> Result<Value, rusqlite::Error> {
    let mut statement = connection.prepare(
        "INSERT OR IGNORE INTO project_comment_seen (project_id, viewer_scope, comment_id)
         SELECT project_id, ?1, id FROM preview_comments
          WHERE project_id = ?2 AND file_path = ?3 AND id = ?4",
    )?;
    for id in comment_ids {
        statement.execute(params![viewer_scope, project_id, file_path, id])?;
    }
    file_state(connection, project_id, viewer_scope, file_path)
}

/// 推进项目级已读时间（只前进不后退）。返回更新后的项目级状态。
pub fn mark_project_read(
    connection: &Connection,
    project_id: &str,
    viewer_scope: &str,
    read_at: i64,
) -> Result<Value, rusqlite::Error> {
    connection.execute(
        "INSERT INTO project_comment_read_state (project_id, viewer_scope, last_read_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(project_id, viewer_scope) DO UPDATE SET
           last_read_at = MAX(project_comment_read_state.last_read_at, excluded.last_read_at)",
        params![project_id, viewer_scope, read_at],
    )?;
    project_state(connection, project_id, viewer_scope)
}

/// `PUT` 请求体的判定结果。
pub enum ReadStateUpdate {
    /// 文件级：一批评论 ID。
    File {
        /// 目标文件（项目内相对路径）。
        file_path: String,
        /// 要标记的评论 ID。
        comment_ids: Vec<String>,
    },
    /// 项目级：时间戳。
    Project {
        /// 客户端给的毫秒时间戳（已压到不晚于当前时刻）。
        read_at: i64,
    },
}

/// 解析 `PUT` 请求体，返回校验错误文案（与上游逐字一致）。
///
/// 判定顺序照上游：只要带了 `filePath` 或 `commentIds` 中任意一个，就走文件级校验，
/// 两个字段都合法才算通过；都不带时才看 `readAt`。
pub fn parse_update(body: &Value, now: i64) -> Result<ReadStateUpdate, &'static str> {
    let has_file_fields = body.get("filePath").is_some() || body.get("commentIds").is_some();
    if has_file_fields {
        let file_path = body.get("filePath").and_then(Value::as_str).map(str::to_string);
        let comment_ids = body
            .get("commentIds")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>());
        let valid_ids = body.get("commentIds").and_then(Value::as_array).is_some_and(|rows| {
            rows.len() <= 500
                && rows.iter().all(|row| {
                    row.as_str()
                        .is_some_and(|id| !id.is_empty() && id.chars().count() <= 256)
                })
        });
        let valid_path = file_path
            .as_deref()
            .is_some_and(|path| !path.trim().is_empty());
        if !valid_path || !valid_ids {
            return Err("filePath and up to 500 commentIds are required");
        }
        return Ok(ReadStateUpdate::File {
            file_path: file_path.unwrap_or_default(),
            comment_ids: comment_ids.unwrap_or_default(),
        });
    }
    let read_at = body
        .get("readAt")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    match read_at {
        // 未来时间压到 now：不能把还没到的评论提前标成已读。
        Some(value) => Ok(ReadStateUpdate::Project {
            read_at: (value as i64).min(now),
        }),
        None => Err("readAt must be a finite number"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最小表结构：两张已读表 + 评论表。
    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE preview_comments (
                   id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   file_path TEXT NOT NULL
                 );
                 CREATE TABLE project_comment_read_state (
                   project_id TEXT NOT NULL,
                   viewer_scope TEXT NOT NULL,
                   last_read_at INTEGER NOT NULL,
                   PRIMARY KEY (project_id, viewer_scope)
                 );
                 CREATE TABLE project_comment_seen (
                   project_id TEXT NOT NULL,
                   viewer_scope TEXT NOT NULL,
                   comment_id TEXT NOT NULL,
                   PRIMARY KEY (project_id, viewer_scope, comment_id)
                 );",
            )
            .expect("建表");
        connection
    }

    #[test]
    fn empty_states_are_facts() {
        let connection = connection();
        assert_eq!(
            file_state(&connection, "p1", LOCAL_VIEWER_SCOPE, "index.html")
                .expect("文件级状态")["seenCommentIds"],
            json!([])
        );
        assert_eq!(
            project_state(&connection, "p1", LOCAL_VIEWER_SCOPE).expect("项目级状态"),
            json!({ "projectId": "p1" })
        );
    }

    #[test]
    fn file_seen_ignores_unknown_ids_and_other_files() {
        let connection = connection();
        connection
            .execute_batch(
                "INSERT INTO preview_comments (id, project_id, file_path) VALUES
                   ('c1','p1','index.html'),
                   ('c2','p1','other.html');",
            )
            .expect("评论行");
        let state = mark_file_seen(
            &connection,
            "p1",
            LOCAL_VIEWER_SCOPE,
            "index.html",
            &["c1".to_string(), "c2".to_string(), "ghost".to_string()],
        )
        .expect("标记已读");
        assert_eq!(state["seenCommentIds"], json!(["c1"]));
    }

    #[test]
    fn project_read_never_rewinds() {
        let connection = connection();
        mark_project_read(&connection, "p1", LOCAL_VIEWER_SCOPE, 200).expect("第一次");
        let state = mark_project_read(&connection, "p1", LOCAL_VIEWER_SCOPE, 100).expect("回退");
        assert_eq!(state["lastReadAt"], json!(200));
    }

    #[test]
    fn update_validation_matches_upstream_messages() {
        assert_eq!(
            parse_update(&json!({ "filePath": " " }), 10).err(),
            Some("filePath and up to 500 commentIds are required")
        );
        assert_eq!(
            parse_update(&json!({}), 10).err(),
            Some("readAt must be a finite number")
        );
        // 未来时间被压到 now。
        match parse_update(&json!({ "readAt": 999 }), 10) {
            Ok(ReadStateUpdate::Project { read_at }) => assert_eq!(read_at, 10),
            _ => panic!("应为项目级更新"),
        }
    }
}
