//! 建项目：`POST /api/projects` 的落库部分。
//!
//! 上游这个处理器有 400+ 行（工作区归属、模板、种子消息、发现简报……）。
//! 本地单机版只做必要的事：**校验 id、写 projects 行、按需写 conversations 行、建目录**。
//! 其余能力等页面真的用到再补，不提前造。

use rusqlite::{Connection, params};
use serde_json::Value;

use crate::projects::{ProjectRow, get_project};

/// 一条建项目请求里我们支持的字段。
pub struct NewProject {
    /// 项目 id（`is_safe_id` 已校验）。
    pub id: String,
    /// 名字。
    pub name: String,
    /// 技能。
    pub skill_id: Option<String>,
    /// 设计系统。
    pub design_system_id: Option<String>,
    /// 待处理提示词。
    pub pending_prompt: Option<String>,
    /// 元数据（原样存 JSON）。
    pub metadata: Option<String>,
    /// 会话 id；没给就生成一个。
    pub conversation_id: Option<String>,
}

/// 上游 `isSafeId`：1..=128 个 `[A-Za-z0-9._-]`，且不能全是点。
pub fn is_safe_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 128 || id.chars().all(|character| character == '.') {
        return false;
    }
    id.chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'))
}

const INSERT_PROJECT: &str = "
    INSERT INTO projects
        (id, name, skill_id, design_system_id, pending_prompt, metadata_json, created_at, updated_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
";

const INSERT_CONVERSATION: &str = "
    INSERT OR IGNORE INTO conversations
        (id, project_id, title, session_mode, created_at, updated_at)
    VALUES (?1, ?2, ?3, 'design', ?4, ?5)
";

/// 建项目，返回落库后的行。`now_ms` 由调用方给，便于测试固定时间。
pub fn create_project(
    connection: &Connection,
    project: &NewProject,
    now_ms: i64,
) -> Result<ProjectRow, rusqlite::Error> {
    connection.execute(
        INSERT_PROJECT,
        params![
            project.id,
            project.name,
            project.skill_id,
            project.design_system_id,
            project.pending_prompt,
            project.metadata,
            now_ms,
            now_ms,
        ],
    )?;

    let conversation_id = project
        .conversation_id
        .clone()
        .unwrap_or_else(|| format!("c-{now_ms}"));
    connection.execute(
        INSERT_CONVERSATION,
        params![conversation_id, project.id, project.name, now_ms, now_ms],
    )?;

    get_project(connection, &project.id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// 从请求体里取出我们认识的字段。
pub fn new_project_from_body(body: &Value) -> Option<NewProject> {
    let id = body.get("id")?.as_str()?.to_string();
    if !is_safe_id(&id) {
        return None;
    }
    let text = |key: &str| {
        body.get(key)
            .and_then(Value::as_str)
            .map(|value| value.to_string())
    };
    Some(NewProject {
        name: text("name").unwrap_or_else(|| "Untitled".to_string()),
        skill_id: text("skillId"),
        design_system_id: text("designSystemId"),
        pending_prompt: text("pendingPrompt"),
        metadata: body
            .get("metadata")
            .map(serde_json::to_string)
            .and_then(Result::ok),
        conversation_id: text("conversationId"),
        id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_init::init_database;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        init_database(&connection).expect("初始化");
        connection
    }

    fn request(id: &str) -> NewProject {
        NewProject {
            id: id.to_string(),
            name: "Demo".to_string(),
            skill_id: None,
            design_system_id: None,
            pending_prompt: None,
            metadata: None,
            conversation_id: None,
        }
    }

    #[test]
    fn creates_project_and_default_conversation() {
        let connection = connection();
        let row = create_project(&connection, &request("p1"), 1_000).expect("建项目");
        assert_eq!(row.id, "p1");
        assert_eq!(row.name, "Demo");

        let conversation: String = connection
            .query_row(
                "SELECT id FROM conversations WHERE project_id = 'p1'",
                [],
                |row| row.get(0),
            )
            .expect("会话");
        assert_eq!(conversation, "c-1000");
    }

    #[test]
    fn honours_requested_conversation_id() {
        let connection = connection();
        let mut project = request("p2");
        project.conversation_id = Some("given-conversation".to_string());
        create_project(&connection, &project, 5).expect("建项目");
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM conversations WHERE id = 'given-conversation'",
                [],
                |row| row.get(0),
            )
            .expect("计数");
        assert_eq!(count, 1);
    }

    #[test]
    fn metadata_is_stored_as_json_text() {
        let connection = connection();
        let mut project = request("p3");
        project.metadata = Some(r#"{"kind":"brand"}"#.to_string());
        create_project(&connection, &project, 7).expect("建项目");
        let stored: Option<String> = connection
            .query_row(
                "SELECT metadata_json FROM projects WHERE id = 'p3'",
                [],
                |row| row.get(0),
            )
            .expect("查询");
        assert_eq!(stored.as_deref(), Some(r#"{"kind":"brand"}"#));
    }

    #[test]
    fn safe_id_rules_match_upstream() {
        assert!(is_safe_id("p1"));
        assert!(is_safe_id("a.b_c-d"));
        assert!(!is_safe_id(""));
        assert!(!is_safe_id(".."));
        assert!(!is_safe_id("a/b"));
        assert!(!is_safe_id(&"x".repeat(129)));
    }

    #[test]
    fn body_parsing_rejects_invalid_id() {
        assert!(new_project_from_body(&serde_json::json!({ "id": "a/b" })).is_none());
        assert!(new_project_from_body(&serde_json::json!({})).is_none());
        let project = new_project_from_body(&serde_json::json!({
            "id": "p9", "name": "N", "skillId": "s", "conversationId": "c9"
        }))
        .expect("应当解析");
        assert_eq!(project.name, "N");
        assert_eq!(project.skill_id.as_deref(), Some("s"));
        assert_eq!(project.conversation_id.as_deref(), Some("c9"));
    }
}
