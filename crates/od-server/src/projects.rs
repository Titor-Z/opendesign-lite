//! `projects` 表的读查询与响应体组装。
//!
//! 一比一移植上游：
//! * `db.ts` 里 `projects` / `workspace_projects` 的列
//! * `listProjects` / `listUnboundProjects` 的语义（未绑定任何工作区的项目才
//!   进无作用域目录）
//! * `GET /api/projects` 与 `GET /api/projects/:id` 的响应形状

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::project_status::{
    BrandMeta, ProjectStatus, brand_aware_project_status, compose_project_display_status,
};

/// 项目行。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    /// 标识。
    pub id: String,
    /// 名字。
    pub name: String,
    /// 技能标识。
    pub skill_id: Option<String>,
    /// 设计系统标识。
    pub design_system_id: Option<String>,
    /// 待处理提示词。
    pub pending_prompt: Option<String>,
    /// 元数据。
    pub metadata: Option<serde_json::Value>,
    /// 创建时间。
    pub created_at: i64,
    /// 更新时间。
    pub updated_at: i64,
}

/// 建表语句（与上游 `db.ts` 逐字一致，去掉外键部分不影响读）。
pub const PROJECTS_SCHEMA: &str = r"
    CREATE TABLE IF NOT EXISTS projects (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      skill_id TEXT,
      design_system_id TEXT,
      pending_prompt TEXT,
      metadata_json TEXT,
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS workspace_projects (
      project_id TEXT PRIMARY KEY,
      workspace_id TEXT NOT NULL,
      visibility TEXT NOT NULL CHECK (visibility IN ('personal', 'team')),
      resource_state TEXT NOT NULL CHECK (resource_state IN ('active', 'frozen', 'deleted'))
    );
";

const PROJECT_COLS: &str = "
  id, name, skill_id, design_system_id, pending_prompt, metadata_json, created_at, updated_at
";

fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectRow> {
    let metadata_raw: Option<String> = row.get(5)?;
    Ok(ProjectRow {
        id: row.get(0)?,
        name: row.get(1)?,
        skill_id: row.get(2)?,
        design_system_id: row.get(3)?,
        pending_prompt: row.get(4)?,
        metadata: metadata_raw.and_then(|raw| serde_json::from_str(&raw).ok()),
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

/// 全部项目，按更新时间倒序。
pub fn list_projects(connection: &Connection) -> Result<Vec<ProjectRow>, rusqlite::Error> {
    let sql = format!("SELECT {PROJECT_COLS} FROM projects ORDER BY updated_at DESC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map([], row_from)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// 上游 `listUnboundProjects`：只返回没有被任何工作区认领的项目。
///
/// 无作用域目录不能把别人工作区里的项目泄漏给匿名调用方——所以是「未绑定」
/// 而不是「全部」。
pub fn list_unbound_projects(connection: &Connection) -> Result<Vec<ProjectRow>, rusqlite::Error> {
    let sql = format!(
        "SELECT {PROJECT_COLS} FROM projects
          WHERE id NOT IN (SELECT project_id FROM workspace_projects)
          ORDER BY updated_at DESC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map([], row_from)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// 单个项目。
pub fn get_project(
    connection: &Connection,
    id: &str,
) -> Result<Option<ProjectRow>, rusqlite::Error> {
    let sql = format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?1");
    connection.query_row(&sql, params![id], row_from).optional()
}

/// 上游 `listProjectsAwaitingInput` 的最简形态：最近一轮运行的文本里出现了
/// 可渲染的 question-form，就认为这个项目在等用户输入。
///
/// 判定本身复用验收层的扫描链（`od-verify`），这里只负责取最后一段文本。
pub fn projects_awaiting_input(connection: &Connection) -> Result<Vec<String>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT project_id, text FROM run_messages
          WHERE text IS NOT NULL
          ORDER BY created_at DESC",
    )?;
    let mut seen: Vec<String> = Vec::new();
    let mut awaiting: Vec<String> = Vec::new();
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (project_id, text) = row?;
        if seen.contains(&project_id) {
            continue;
        }
        seen.push(project_id.clone());
        if od_verify::chat_protocol::emitted_renderable_question_form(&text) {
            awaiting.push(project_id);
        }
    }
    Ok(awaiting)
}

/// 响应里的单个项目。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectResponseItem {
    /// 项目本体。
    #[serde(flatten)]
    pub project: ProjectRow,
    /// 无作用域目录里恒为 `null`（工作区绑定的项目不出现在这里）。
    pub workspace_id: Option<String>,
    /// 显示状态。
    pub status: ProjectStatus,
}

/// 组装 `GET /api/projects` 的响应体。
pub fn projects_response(
    projects: Vec<ProjectRow>,
    awaiting_input: &[String],
    status_of: &dyn Fn(&ProjectRow) -> ProjectStatus,
) -> serde_json::Value {
    let items: Vec<ProjectResponseItem> = projects
        .into_iter()
        .map(|project| {
            let base = status_of(&project);
            let composed = compose_project_display_status(
                &base,
                &|id| awaiting_input.iter().any(|known| known == id),
                &project.id,
            );
            // 品牌项目在列表里还要借用品牌状态；元数据缺失时原样保留。
            let (kind, brand_id) = brand_fields(&project);
            let status =
                brand_aware_project_status(&composed, kind.as_deref(), brand_id.as_deref(), None);
            ProjectResponseItem {
                project,
                workspace_id: None,
                status,
            }
        })
        .collect();
    serde_json::json!({ "projects": items })
}

/// 从元数据里取 `kind` 与 `brandId`。
pub fn brand_fields(project: &ProjectRow) -> (Option<String>, Option<String>) {
    let Some(metadata) = project.metadata.as_ref() else {
        return (None, None);
    };
    let kind = metadata
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .map(|value| value.to_string());
    let brand_id = metadata
        .get("brandId")
        .and_then(serde_json::Value::as_str)
        .map(|value| value.to_string());
    (kind, brand_id)
}

/// 组装 `GET /api/projects/:id` 的响应体。
pub fn project_detail_response(
    project: &ProjectRow,
    awaiting_input: &[String],
    brand_meta: Option<&BrandMeta>,
) -> Option<serde_json::Value> {
    let base = ProjectStatus {
        value: "not_started".to_string(),
        updated_at: Some(project.updated_at),
        run_id: None,
    };
    let composed = compose_project_display_status(
        &base,
        &|id| awaiting_input.iter().any(|known| known == id),
        &project.id,
    );
    let (kind, brand_id) = brand_fields(project);
    let status =
        brand_aware_project_status(&composed, kind.as_deref(), brand_id.as_deref(), brand_meta);
    Some(serde_json::json!({ "project": project, "status": status }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection.execute_batch(PROJECTS_SCHEMA).expect("建表");
        connection
            .execute_batch(
                "CREATE TABLE run_messages (
                   project_id TEXT NOT NULL,
                   text TEXT,
                   created_at INTEGER NOT NULL
                 );",
            )
            .expect("运行消息表");
        connection
    }

    fn insert(
        connection: &Connection,
        id: &str,
        name: &str,
        updated_at: i64,
        metadata: Option<&str>,
    ) {
        connection
            .execute(
                "INSERT INTO projects (id, name, skill_id, design_system_id, pending_prompt, metadata_json, created_at, updated_at)
                 VALUES (?1, ?2, NULL, NULL, NULL, ?3, 0, ?4)",
                params![id, name, metadata, updated_at],
            )
            .expect("插入项目");
    }

    /// 像上游那样带上 `updatedAt` 的状态来源。
    fn started_at(project: &ProjectRow) -> ProjectStatus {
        ProjectStatus {
            value: "not_started".to_string(),
            updated_at: Some(project.updated_at),
            run_id: None,
        }
    }

    #[test]
    fn unbound_excludes_workspace_claimed_projects() {
        let connection = connection();
        insert(&connection, "p1", "one", 10, None);
        insert(&connection, "p2", "two", 20, None);
        connection
            .execute(
                "INSERT INTO workspace_projects (project_id, workspace_id, visibility, resource_state)
                 VALUES ('p2', 'w1', 'team', 'active')",
                [],
            )
            .expect("绑定");
        let unbound = list_unbound_projects(&connection).expect("查询");
        assert_eq!(unbound.len(), 1);
        assert_eq!(unbound[0].id, "p1");
        // 全量仍然是两条。
        assert_eq!(list_projects(&connection).expect("查询").len(), 2);
    }

    #[test]
    fn list_orders_by_updated_at_desc() {
        let connection = connection();
        insert(&connection, "old", "old", 1, None);
        insert(&connection, "new", "new", 2, None);
        let rows = list_projects(&connection).expect("查询");
        assert_eq!(rows[0].id, "new");
    }

    #[test]
    fn metadata_json_is_parsed() {
        let connection = connection();
        insert(
            &connection,
            "p1",
            "one",
            1,
            Some(r#"{"kind":"brand","brandId":"b1"}"#),
        );
        let project = get_project(&connection, "p1").expect("查询").expect("存在");
        assert_eq!(project.metadata.as_ref().unwrap()["kind"], "brand");
        let (kind, brand_id) = brand_fields(&project);
        assert_eq!(kind.as_deref(), Some("brand"));
        assert_eq!(brand_id.as_deref(), Some("b1"));
    }

    #[test]
    fn malformed_metadata_is_none() {
        let connection = connection();
        insert(&connection, "p1", "one", 1, Some("not json"));
        let project = get_project(&connection, "p1").expect("查询").expect("存在");
        assert_eq!(project.metadata, None);
    }

    #[test]
    fn awaiting_input_uses_latest_message_only() {
        let connection = connection();
        insert(&connection, "p1", "one", 1, None);
        let form = r#"<question-form>{"questions":[{"id":"a"}]}</question-form>"#;
        // 最新一条不再提问，旧的那条提问过 —— 不该算「在等输入」。
        connection
            .execute_batch(&format!(
                "INSERT INTO run_messages VALUES ('p1', '{form}', 1);
                 INSERT INTO run_messages VALUES ('p1', 'done', 2);"
            ))
            .expect("消息");
        assert!(
            projects_awaiting_input(&connection)
                .expect("查询")
                .is_empty()
        );

        connection
            .execute(
                "INSERT INTO run_messages VALUES ('p1', ?1, 3)",
                params![form],
            )
            .expect("消息");
        assert_eq!(
            projects_awaiting_input(&connection).expect("查询"),
            vec!["p1".to_string()]
        );
    }

    #[test]
    fn response_shape_matches_upstream() {
        let connection = connection();
        insert(&connection, "p1", "one", 5, None);
        let projects = list_unbound_projects(&connection).expect("查询");
        let body = projects_response(projects, &[], &started_at);
        let first = &body["projects"][0];
        assert_eq!(first["id"], "p1");
        assert_eq!(first["name"], "one");
        assert_eq!(first["workspaceId"], serde_json::Value::Null);
        assert_eq!(first["status"]["value"], "not_started");
        assert_eq!(first["status"]["updatedAt"], 5);
    }

    #[test]
    fn awaiting_input_overrides_succeeded_in_response() {
        let connection = connection();
        insert(&connection, "p1", "one", 5, None);
        let projects = list_unbound_projects(&connection).expect("查询");
        let succeeded = |_: &ProjectRow| ProjectStatus::new("succeeded");
        let body = projects_response(projects, &["p1".to_string()], &succeeded);
        assert_eq!(body["projects"][0]["status"]["value"], "awaiting_input");
    }
}
