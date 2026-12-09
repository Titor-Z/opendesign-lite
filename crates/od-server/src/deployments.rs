//! 部署记录读取：`GET /api/projects/:id/deployments`。
//!
//! 这个端点**只读本地 sqlite**，不联网：上游 `routes/deploy.ts` 先查项目、再查
//! `deployments` 表，最后用 `publicDeployments()` 把 `providerMetadata` 剥掉。
//! 真正需要云端的 `POST /api/projects/:id/deploy` 仍按 `rust/SURFACE.md` 不做。
//!
//! 行 → 响应体的变换照上游 `db.ts::normalizeDeployment`：
//!
//! * `providerMetadataJson` 解析成对象；不是对象就当没有；
//! * `cloudflarePages` 从 `providerMetadata.cloudflarePages` 提出来单独一节；
//! * `deploymentId` / `statusMessage` / `reachableAt` 为 `null` 时**不出现**
//!   （`undefined` 会被 JSON 序列化丢掉）；
//! * `deploymentCount` 缺省回 1，`target` 只认 `production`，其余一律 `preview`。

use rusqlite::{Connection, params};
use serde_json::{Value, json};

/// 查询列（与上游 `DEPLOYMENT_COLS` 一致）。
const DEPLOYMENT_COLS: &str = "
  id, project_id, file_name, provider_id, url, deployment_id,
  deployment_count, target, status, status_message, reachable_at,
  provider_metadata_json, created_at, updated_at
";

/// 某项目的部署记录，按更新时间倒序。
pub fn list(connection: &Connection, project_id: &str) -> Result<Vec<Value>, rusqlite::Error> {
    let sql = format!(
        "SELECT {DEPLOYMENT_COLS} FROM deployments WHERE project_id = ?1 ORDER BY updated_at DESC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![project_id], |row| {
        // 列顺序与 DEPLOYMENT_COLS 对齐。
        let provider_metadata_raw: Option<String> = row.get(11)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<i64>>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, Option<String>>(8)?,
            row.get::<_, Option<String>>(9)?,
            row.get::<_, Option<i64>>(10)?,
            provider_metadata_raw,
            row.get::<_, i64>(12)?,
            row.get::<_, i64>(13)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (
            id,
            project_id,
            file_name,
            provider_id,
            url,
            deployment_id,
            deployment_count,
            target,
            status,
            status_message,
            reachable_at,
            provider_metadata_raw,
            created_at,
            updated_at,
        ) = row?;
        out.push(public_shape(DeploymentRow {
            id,
            project_id,
            file_name,
            provider_id,
            url,
            deployment_id,
            deployment_count,
            target,
            status,
            status_message,
            reachable_at,
            provider_metadata_raw,
            created_at,
            updated_at,
        }));
    }
    Ok(out)
}

/// 一行部署记录（已按列读出）。
struct DeploymentRow {
    id: String,
    project_id: String,
    file_name: String,
    provider_id: String,
    url: String,
    deployment_id: Option<String>,
    deployment_count: Option<i64>,
    target: Option<String>,
    status: Option<String>,
    status_message: Option<String>,
    reachable_at: Option<i64>,
    provider_metadata_raw: Option<String>,
    created_at: i64,
    updated_at: i64,
}

/// 行 → 对外形状（`providerMetadata` 不进响应）。
fn public_shape(row: DeploymentRow) -> Value {
    let provider_metadata = row
        .provider_metadata_raw
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .filter(Value::is_object);
    let cloudflare_pages = provider_metadata
        .as_ref()
        .and_then(|meta| meta.get("cloudflarePages"))
        .filter(|value| value.is_object())
        .cloned();

    let mut value = json!({
        "id": row.id,
        "projectId": row.project_id,
        "fileName": row.file_name,
        "providerId": row.provider_id,
        "url": row.url,
        "deploymentCount": row.deployment_count.unwrap_or(1),
        "target": match row.target.as_deref() {
            Some("production") => "production",
            _ => "preview",
        },
        "status": row.status.filter(|text| !text.is_empty()).unwrap_or_else(|| "ready".to_string()),
        "createdAt": row.created_at,
        "updatedAt": row.updated_at,
    });
    if let Some(deployment_id) = row.deployment_id {
        value["deploymentId"] = json!(deployment_id);
    }
    if let Some(status_message) = row.status_message {
        value["statusMessage"] = json!(status_message);
    }
    if let Some(reachable_at) = row.reachable_at {
        value["reachableAt"] = json!(reachable_at);
    }
    if let Some(cloudflare_pages) = cloudflare_pages {
        value["cloudflarePages"] = cloudflare_pages;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 建一张与上游同形状的 `deployments` 表。
    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE deployments (
                   id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   file_name TEXT NOT NULL,
                   provider_id TEXT NOT NULL,
                   url TEXT NOT NULL,
                   deployment_id TEXT,
                   deployment_count INTEGER,
                   target TEXT,
                   status TEXT NOT NULL DEFAULT 'ready',
                   status_message TEXT,
                   reachable_at INTEGER,
                   provider_metadata_json TEXT,
                   created_at INTEGER NOT NULL,
                   updated_at INTEGER NOT NULL
                 );",
            )
            .expect("建表");
        connection
    }

    #[test]
    fn empty_project_has_empty_list() {
        let connection = connection();
        assert_eq!(list(&connection, "p1").expect("查询"), Vec::<Value>::new());
    }

    #[test]
    fn provider_metadata_is_stripped_but_cloudflare_pages_is_kept() {
        let connection = connection();
        connection
            .execute_batch(
                "INSERT INTO deployments
                   (id, project_id, file_name, provider_id, url, deployment_id, deployment_count,
                    target, status, status_message, reachable_at, provider_metadata_json,
                    created_at, updated_at)
                 VALUES
                   ('d1','p1','index.html','cloudflare-pages','https://x.pages.dev',NULL,2,
                    'production','ready',NULL,NULL,
                    '{\"secret\":\"s\",\"cloudflarePages\":{\"projectName\":\"x\"}}',1,2);",
            )
            .expect("插入");
        let rows = list(&connection, "p1").expect("查询");
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert!(row.get("providerMetadata").is_none());
        assert_eq!(row["cloudflarePages"]["projectName"], json!("x"));
        assert_eq!(row["target"], json!("production"));
        assert_eq!(row["deploymentCount"], json!(2));
        assert!(row.get("deploymentId").is_none());
    }
}
