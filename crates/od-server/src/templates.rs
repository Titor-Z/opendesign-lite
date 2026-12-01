//! 模板目录：`/api/templates` 与 `/api/templates/:id`。
//!
//! 一比一移植上游 `db.ts` 的 `listTemplates` / `getTemplate` / `normalizeTemplate`：
//! 同样的 SELECT、同样的 `ORDER BY created_at DESC`、同样的坏 JSON 降级。

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

/// 一个模板。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateRow {
    /// 标识。
    pub id: String,
    /// 名字。
    pub name: String,
    /// 描述；空则不出现在 JSON 里（上游是 `undefined`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// 来源项目。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_project_id: Option<String>,
    /// 文件清单（已解析）。
    pub files: serde_json::Value,
    /// 创建时间。
    pub created_at: i64,
}

const COLS: &str = "id, name, description, source_project_id, files_json, created_at";

/// 上游 `normalizeTemplate`：`files_json` 解析失败时退化成空数组。
fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<TemplateRow> {
    let raw: String = row.get(4)?;
    let files = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .filter(|value| value.is_array())
        .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
    Ok(TemplateRow {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        source_project_id: row.get(3)?,
        files,
        created_at: row.get(5)?,
    })
}

/// 全部模板，最近创建的在前。
pub fn list_templates(connection: &Connection) -> Result<Vec<TemplateRow>, rusqlite::Error> {
    let sql = format!("SELECT {COLS} FROM templates ORDER BY created_at DESC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map([], row_from)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// 单个模板。
pub fn get_template(
    connection: &Connection,
    id: &str,
) -> Result<Option<TemplateRow>, rusqlite::Error> {
    let sql = format!("SELECT {COLS} FROM templates WHERE id = ?1");
    connection.query_row(&sql, params![id], row_from).optional()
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

    fn insert(connection: &Connection, id: &str, name: &str, files: &str, created_at: i64) {
        connection
            .execute(
                "INSERT INTO templates (id, name, description, source_project_id, files_json, created_at)
                 VALUES (?1, ?2, NULL, NULL, ?3, ?4)",
                params![id, name, files, created_at],
            )
            .expect("插入模板");
    }

    #[test]
    fn empty_catalog_returns_empty_list() {
        let connection = connection();
        assert!(list_templates(&connection).expect("查询").is_empty());
    }

    #[test]
    fn lists_newest_first() {
        let connection = connection();
        insert(&connection, "old", "Old", "[]", 1);
        insert(&connection, "new", "New", "[]", 2);
        let rows = list_templates(&connection).expect("查询");
        assert_eq!(rows[0].id, "new");
        assert_eq!(rows[1].id, "old");
    }

    #[test]
    fn files_json_is_parsed_and_bad_json_degrades() {
        let connection = connection();
        insert(&connection, "t1", "T1", r#"[{"path":"a.html"}]"#, 1);
        insert(&connection, "t2", "T2", "not json", 2);
        let rows = list_templates(&connection).expect("查询");
        let t1 = rows.iter().find(|row| row.id == "t1").expect("t1");
        assert_eq!(t1.files[0]["path"], "a.html");
        let t2 = rows.iter().find(|row| row.id == "t2").expect("t2");
        assert_eq!(t2.files, serde_json::Value::Array(Vec::new()));
    }

    #[test]
    fn get_template_by_id() {
        let connection = connection();
        insert(&connection, "t1", "T1", "[]", 1);
        assert_eq!(
            get_template(&connection, "t1")
                .expect("查询")
                .expect("存在")
                .name,
            "T1"
        );
        assert!(get_template(&connection, "nope").expect("查询").is_none());
    }
}
