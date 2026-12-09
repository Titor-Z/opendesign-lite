//! 建项目：`POST /api/projects` 的落库部分。
//!
//! 上游这个处理器有 400+ 行（工作区归属、模板、种子消息、发现简报……）。
//! 本地单机版只做必要的事：**校验 id、写 projects 行、按需写 conversations 行、建目录**。
//! 其余能力等页面真的用到再补，不提前造。

use rusqlite::{Connection, params};
use serde_json::{Value, json};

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
    /// 选中的项目位置 id；缺省用配置里的默认值，再缺省就是内置管理目录。
    pub project_location_id: Option<String>,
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
        project_location_id: text("projectLocationId"),
        id,
    })
}

/// 解析并创建项目目录，返回 `(目录, 要写入 metadata 的 JSON)`。
///
/// 规则照抄上游 `projects.ts` + `project-locations.ts`：
/// * 选内置位置（`default` 或未配置）→ 管理目录 `<data>/projects/<id>`，不写 `baseDir`；
/// * 选外部位置 → `<location.path>/<projectId>`（上游 `locationProjectDir`），
///   并写 `baseDir` / `projectLocationId` / `importedFrom: 'project-location'`；
/// * 未知位置 id → 报错（调用方回 400 `unknown project location`）。
pub fn resolve_create_target(
    data_dir: &std::path::Path,
    project: &NewProject,
) -> Result<(std::path::PathBuf, Option<serde_json::Value>), String> {
    let requested = project.project_location_id.clone().or_else(|| {
        crate::app_config::read_config(data_dir)
            .get("defaultProjectLocationId")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let Some(location_id) = requested.filter(|id| !id.is_empty()) else {
        return Ok((
            crate::paths::managed_projects_root(data_dir).join(&project.id),
            None,
        ));
    };
    if location_id == crate::app_config::BUILT_IN_PROJECT_LOCATION_ID {
        return Ok((
            crate::paths::managed_projects_root(data_dir).join(&project.id),
            None,
        ));
    }
    let location = crate::app_config::configured_locations(data_dir)
        .into_iter()
        .find(|candidate| candidate.id == location_id)
        .ok_or_else(|| "unknown project location".to_string())?;
    let root = std::path::Path::new(&location.path);
    if !root.is_absolute() || !root.is_dir() {
        return Err("unknown project location".to_string());
    }
    // 与上游 `locationProjectDir` 一致：子目录名就是 project id（已通过 is_safe_id）。
    let dir = root.join(&project.id);
    // Windows 的 canonicalize 带 `\\?\` 前缀，写进 metadata 会让文件树与提示词
    // 出现怪路径，所以统一去前缀（`app_config::normalize_absolute_path`）。
    let base_dir = crate::app_config::normalize_absolute_path(&dir)
        .unwrap_or_else(|| dir.to_string_lossy().to_string());
    let metadata = json!({
        "baseDir": base_dir,
        "importedFrom": "project-location",
        "projectLocationId": location.id,
    });
    Ok((dir, Some(metadata)))
}

/// 把请求体给出的 metadata 与 location 推导出的 metadata 合并。
///
/// 顺序：客户端 metadata 先铺，location 字段后覆盖（那些是 daemon 所有的）。
pub fn merge_metadata(client: Option<Value>, location: Option<Value>) -> Option<Value> {
    match (client, location) {
        (None, None) => None,
        (Some(value), None) => Some(value),
        (None, Some(value)) => Some(value),
        (Some(Value::Object(mut base)), Some(Value::Object(extra))) => {
            for (key, value) in extra {
                base.insert(key, value);
            }
            Some(Value::Object(base))
        }
        (Some(_), Some(value)) => Some(value),
    }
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
            project_location_id: None,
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

    /// 选外部项目位置：目录 = `<location>/<projectId>`，且 metadata 带 baseDir。
    #[test]
    fn external_location_puts_project_under_location() {
        let data = std::env::temp_dir().join("od-create-location");
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("数据目录");
        let designs = data.join("designs");
        std::fs::create_dir_all(&designs).expect("位置目录");
        crate::app_config::write_project_locations(
            &data,
            &json!({ "locations": [{ "id": "loc-a", "name": "A", "path": designs.to_string_lossy() }] }),
        )
        .expect("写位置");

        let mut project = request("p9");
        project.project_location_id = Some("loc-a".to_string());
        let (dir, metadata) = resolve_create_target(&data, &project).expect("解析");
        assert_eq!(dir, designs.join("p9"));
        let metadata = metadata.expect("带 metadata");
        assert_eq!(metadata["projectLocationId"], "loc-a");
        assert_eq!(metadata["importedFrom"], "project-location");
        assert!(
            metadata["baseDir"]
                .as_str()
                .expect("baseDir")
                .replace('\\', "/")
                .ends_with("designs/p9")
        );
    }

    /// 内置位置不写 baseDir；未知位置报错。
    #[test]
    fn built_in_and_unknown_locations() {
        let data = std::env::temp_dir().join("od-create-location-default");
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("数据目录");

        let mut project = request("p1");
        project.project_location_id = Some("default".to_string());
        let (dir, metadata) = resolve_create_target(&data, &project).expect("内置");
        assert_eq!(dir, crate::paths::managed_projects_root(&data).join("p1"));
        assert!(metadata.is_none(), "内置不写 baseDir");

        let mut project = request("p2");
        project.project_location_id = Some("ghost".to_string());
        assert_eq!(
            resolve_create_target(&data, &project).unwrap_err(),
            "unknown project location"
        );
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
