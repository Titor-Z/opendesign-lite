//! 项目页签状态：`GET/PUT /api/projects/:id/tabs`。
//!
//! 照抄上游 `db.ts` 的 `listTabs` / `setTabs`：`tabs` 表存归一化行，
//! `tabs_state` 表存整份状态 JSON。读取时优先用 `tabs_state` 的快照，
//! 没有快照（或坏 JSON）才回退到行推导——顺序反了会把浏览器页签弄丢。

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// 上游 `db.ts` `migrate()` 里的 tabs 两张表 DDL（照抄）。
pub const TABS_DDL: &str = r#"
    CREATE TABLE IF NOT EXISTS tabs (
      project_id TEXT NOT NULL,
      name TEXT NOT NULL,
      position INTEGER NOT NULL,
      is_active INTEGER NOT NULL DEFAULT 0,
      PRIMARY KEY(project_id, name),
      FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
    );

    CREATE TABLE IF NOT EXISTS tabs_state (
      project_id TEXT PRIMARY KEY,
      updated_at INTEGER NOT NULL,
      state_json TEXT,
      FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
    );

    CREATE INDEX IF NOT EXISTS idx_tabs_project
      ON tabs(project_id, position);
"#;

/// 建表（幂等），由 `init_database` 调用。
pub fn ensure_schema(connection: &Connection) -> Result<(), rusqlite::Error> {
    connection.execute_batch(TABS_DDL)
}

/// 上游 `ProjectTabsState`：页签名 + 当前激活页 + 可选的浏览器页签。
/// 键名由 `rename_all = "camelCase"` 映射；读写两侧都要解析。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TabsState {
    tabs: Vec<String>,
    active: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    browser_tabs: Option<Vec<Value>>,
}

/// 读侧入口（上游 `listTabs`）。
pub fn list(connection: &Connection, project_id: &str) -> Value {
    let (names, active) = load_tab_rows(connection, project_id);
    let Some(state_row) = state_json_of(connection, project_id) else {
        return fallback_state(names, active);
    };
    let Ok(parsed) = serde_json::from_str::<TabsState>(&state_row) else {
        return fallback_state(names, active);
    };
    let mut out = json!({
        "tabs": parsed.tabs,
        "active": parsed.active,
        "hasSavedState": true,
        "updatedAt": Value::Null,
    });
    if let Some(browser) = parsed.browser_tabs {
        out["browserTabs"] = json!(browser);
    }
    out
}

/// 取 `tabs_state` 的整份快照 JSON；项目没有快照时返回 `None`。
fn state_json_of(connection: &Connection, project_id: &str) -> Option<String> {
    connection
        .prepare("SELECT state_json FROM tabs_state WHERE project_id = ?1")
        .ok()?
        .query_row(params![project_id], |row| row.get::<_, String>(0))
        .ok()
}

/// 行表推导结果：页签名（按 position 升序）与第一个激活页。
fn load_tab_rows(connection: &Connection, project_id: &str) -> (Vec<String>, Option<String>) {
    let (mut names, mut active) = (Vec::new(), None);
    if let Ok(mut statement) = connection.prepare(
        "SELECT name, position, is_active FROM tabs WHERE project_id = ?1 ORDER BY position ASC",
    ) && let Ok(rows) = statement.query_map(params![project_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, bool>(2)?))
    }) {
        for row in rows.flatten() {
            if active.is_none() && row.1 {
                active = Some(row.0.clone());
            }
            names.push(row.0);
        }
    }
    (names, active)
}

/// 无快照（或快照坏掉）时的回退形状。
fn fallback_state(names: Vec<String>, active: Option<String>) -> Value {
    json!({
        "tabs": names,
        "active": active,
        "hasSavedState": !names.is_empty(),
        "updatedAt": Value::Null,
    })
}

/// 写入侧（上游 `setTabs`）：先整份快照落 `tabs_state`，再重写行表。
/// 入参缺省与上游解构默认一致：`tabs`/`browserTabs` 缺失即空数组，
/// 只有类型不合法（`tabs` 不是字符串数组）才报 400。
pub fn set_state(
    connection: &Connection,
    project_id: &str,
    input: &Value,
) -> Result<Value, String> {
    // 缺省与上游解构默认一致：`tabs`/`browserTabs` 缺失即空数组。
    let tabs_input = input.get("tabs").and_then(Value::as_array);
    if let Some(rows) = tabs_input
        && rows.iter().any(|row| !row.is_string())
    {
        return Err("tabs must be string[]".to_string());
    }
    let tabs = tabs_input
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let active = input
        .get("active")
        .and_then(Value::as_str)
        .map(|name| name.to_string());
    // browserTabs：上游逐条校验（normalizeBrowserWorkspaceTab）；本实现
    // 保留对象/字符串条目、丢弃其余，差异登记在 rust/REPLAY.md。
    let browser_tabs = input
        .get("browserTabs")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter(|item| item.is_object() || item.is_string())
                .cloned()
                .collect::<Vec<_>>()
        });
    let state = TabsState {
        tabs,
        active: active.clone(),
        browser_tabs,
    };
    let now = now_millis();
    let state_json = serde_json::to_string(&state).map_err(|error| error.to_string())?;
    // `unchecked_transaction` 不需要可变借用（调用方持锁 guard 时只能共享借用）。
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "INSERT INTO tabs_state (project_id, updated_at, state_json)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(project_id) DO UPDATE SET
               updated_at = excluded.updated_at,
               state_json = excluded.state_json",
            params![project_id, now, state_json],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "DELETE FROM tabs WHERE project_id = ?1",
            params![project_id],
        )
        .map_err(|error| error.to_string())?;
    {
        let mut insert = transaction
            .prepare(
                "INSERT INTO tabs (project_id, name, position, is_active) VALUES (?1, ?2, ?3, ?4)",
            )
            .map_err(|error| error.to_string())?;
        for (position, name) in state.tabs.iter().enumerate() {
            insert
                .execute(params![
                    project_id,
                    name,
                    position as i64,
                    active.as_deref() == Some(name.as_str())
                ])
                .map_err(|error| error.to_string())?;
        }
    }
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(list(connection, project_id))
}

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS tabs (
                   project_id TEXT NOT NULL,
                   name TEXT NOT NULL,
                   position INTEGER NOT NULL,
                   is_active INTEGER NOT NULL DEFAULT 0,
                   PRIMARY KEY(project_id, name)
                 );
                 CREATE TABLE IF NOT EXISTS tabs_state (
                   project_id TEXT PRIMARY KEY,
                   updated_at INTEGER NOT NULL,
                   state_json TEXT
                 );",
            )
            .expect("建表");
        connection
    }

    #[test]
    fn empty_state_is_a_fact_not_an_error() {
        let connection = connection();
        let out = list(&connection, "p1");
        assert_eq!(out["tabs"], json!([]));
        assert_eq!(out["active"], Value::Null);
    }

    #[test]
    fn set_then_list_roundtrips() {
        let connection = connection();
        let out = set_state(
            &connection,
            "p1",
            &json!({ "tabs": ["a", "b"], "active": "b", "browserTabs": [] }),
        )
        .expect("写入");
        assert_eq!(out["tabs"], json!(["a", "b"]));
        assert_eq!(out["active"], json!("b"));
        assert_eq!(out["hasSavedState"], json!(true));
        // 行表与快照一致。
        let rows: Vec<String> = connection
            .prepare("SELECT name FROM tabs WHERE project_id = 'p1' ORDER BY position")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(rows, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn invalid_tabs_shape_is_400_not_a_crash() {
        let connection = connection();
        assert!(set_state(&connection, "p1", &json!({ "tabs": ["a", 3] })).is_err());
    }
}
