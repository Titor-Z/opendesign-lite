//! `critique_runs` 的 sqlite 持久化。
//!
//! 一比一移植上游 `apps/daemon/src/critique/persistence.ts`：同一张表、同一批
//! 列、同一套状态白名单、同样的 `rounds_json` 两种编码（裸数组 / 带
//! `recoveryReason` 的信封）都要能读。

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

/// 允许持久化的状态。`legacy` 与 `running` 也在内：前者是老数据的占位，
/// 后者是运行中的行。
pub const VALID_STATUSES: [&str; 8] = [
    "shipped",
    "below_threshold",
    "timed_out",
    "interrupted",
    "degraded",
    "failed",
    "legacy",
    "running",
];

/// 建表语句，与上游逐字一致（含索引与 CHECK 约束）。
const SCHEMA: &str = r"
    CREATE TABLE IF NOT EXISTS critique_runs (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL,
      conversation_id TEXT,
      artifact_path TEXT,
      status TEXT NOT NULL CHECK (status IN
        ('shipped','below_threshold','timed_out','interrupted','degraded','failed','legacy','running')),
      score REAL,
      rounds_json TEXT NOT NULL DEFAULT '[]',
      transcript_path TEXT,
      protocol_version INTEGER NOT NULL,
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL,
      FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE,
      FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE SET NULL
    );

    CREATE INDEX IF NOT EXISTS idx_critique_runs_project
      ON critique_runs(project_id, updated_at DESC);

    CREATE INDEX IF NOT EXISTS idx_critique_runs_status
      ON critique_runs(status);
";

/// 一行评审记录（对外字段名与上游一致）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CritiqueRunRow {
    /// 运行标识。
    pub id: String,
    /// 项目标识。
    pub project_id: String,
    /// 会话标识。
    pub conversation_id: Option<String>,
    /// 产物路径。
    pub artifact_path: Option<String>,
    /// 状态。
    pub status: String,
    /// 合成分。
    pub score: Option<f64>,
    /// 每轮摘要。
    pub rounds: Value,
    /// 转录路径。
    pub transcript_path: Option<String>,
    /// 协议版本。
    pub protocol_version: u32,
    /// 创建时间（毫秒）。
    pub created_at: i64,
    /// 更新时间（毫秒）。
    pub updated_at: i64,
}

/// 插入参数。
#[derive(Debug, Clone)]
pub struct CritiqueRunInsert {
    /// 运行标识。
    pub id: String,
    /// 项目标识。
    pub project_id: String,
    /// 会话标识。
    pub conversation_id: Option<String>,
    /// 产物路径。
    pub artifact_path: Option<String>,
    /// 状态。
    pub status: String,
    /// 合成分。
    pub score: Option<f64>,
    /// 每轮摘要。
    pub rounds: Option<Value>,
    /// 转录路径。
    pub transcript_path: Option<String>,
    /// 协议版本。
    pub protocol_version: u32,
    /// 创建时间（毫秒）。
    pub created_at: i64,
    /// 更新时间（毫秒）。
    pub updated_at: i64,
}

/// 更新补丁：`None` 表示「不改这一列」。
#[derive(Debug, Clone, Default)]
pub struct CritiqueRunPatch {
    /// 状态。
    pub status: Option<String>,
    /// 合成分；`Some(None)` 表示清空。
    pub score: Option<Option<f64>>,
    /// 每轮摘要。
    pub rounds: Option<Value>,
    /// 转录路径；`Some(None)` 表示清空。
    pub transcript_path: Option<Option<String>>,
    /// 产物路径；`Some(None)` 表示清空。
    pub artifact_path: Option<Option<String>>,
    /// 更新时间。
    pub updated_at: Option<i64>,
}

/// 持久化错误。
#[derive(Debug)]
pub enum StoreError {
    /// sqlite 层错误。
    Sqlite(rusqlite::Error),
    /// 状态不在白名单内。
    InvalidStatus(String),
    /// 插入后取不到行（理论上不会发生）。
    MissingAfterInsert(String),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError::Sqlite(error)
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Sqlite(error) => write!(formatter, "sqlite: {error}"),
            StoreError::InvalidStatus(status) => write!(
                formatter,
                "Invalid critique run status: \"{status}\". Must be one of: {}",
                VALID_STATUSES.join(", ")
            ),
            StoreError::MissingAfterInsert(id) => {
                write!(formatter, "Failed to fetch critique run after insert: {id}")
            }
        }
    }
}

impl std::error::Error for StoreError {}

/// 建表（幂等）。
pub fn init_schema(connection: &Connection) -> Result<(), StoreError> {
    connection.execute_batch(SCHEMA)?;
    Ok(())
}

/// 上游 `serializeRoundsPayload`：没有 `recoveryReason` 时存裸数组。
fn serialize_rounds(rounds: &Value) -> String {
    serde_json::to_string(rounds).unwrap_or_else(|_| "[]".to_string())
}

/// 上游 `parseRoundsPayload`：裸数组与信封两种格式都要能读，坏数据退化成空数组。
fn parse_rounds(raw: &str) -> Value {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(items)) => Value::Array(items),
        Ok(Value::Object(map)) => map
            .get("rounds")
            .filter(|value| value.is_array())
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
        _ => Value::Array(Vec::new()),
    }
}

const COLS: &str = "
  id,
  project_id,
  conversation_id,
  artifact_path,
  status,
  score,
  rounds_json,
  transcript_path,
  protocol_version,
  created_at,
  updated_at
";

/// 插入一行并回读。
pub fn insert_run(
    connection: &Connection,
    input: &CritiqueRunInsert,
) -> Result<CritiqueRunRow, StoreError> {
    if !VALID_STATUSES.contains(&input.status.as_str()) {
        return Err(StoreError::InvalidStatus(input.status.clone()));
    }
    let rounds = input.rounds.clone().unwrap_or(Value::Array(Vec::new()));
    connection.execute(
        "INSERT INTO critique_runs
           (id, project_id, conversation_id, artifact_path, status, score,
            rounds_json, transcript_path, protocol_version, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            input.id,
            input.project_id,
            input.conversation_id,
            input.artifact_path,
            input.status,
            input.score,
            serialize_rounds(&rounds),
            input.transcript_path,
            i64::from(input.protocol_version),
            input.created_at,
            input.updated_at,
        ],
    )?;
    get_run(connection, &input.id)?.ok_or_else(|| StoreError::MissingAfterInsert(input.id.clone()))
}

/// 按 id 取一行。
pub fn get_run(connection: &Connection, id: &str) -> Result<Option<CritiqueRunRow>, StoreError> {
    let sql = format!("SELECT {COLS} FROM critique_runs WHERE id = ?1");
    let row = connection
        .query_row(&sql, params![id], |row| {
            Ok(CritiqueRunRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                conversation_id: row.get(2)?,
                artifact_path: row.get(3)?,
                status: row.get(4)?,
                score: row.get(5)?,
                rounds: parse_rounds(&row.get::<_, String>(6)?),
                transcript_path: row.get(7)?,
                protocol_version: row.get::<_, i64>(8)? as u32,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })
        .optional()?;
    Ok(row)
}

/// 打补丁；行不存在时返回 `None`。`updated_at` 总是会被刷新。
pub fn update_run(
    connection: &Connection,
    id: &str,
    patch: &CritiqueRunPatch,
    now_ms: i64,
) -> Result<Option<CritiqueRunRow>, StoreError> {
    let Some(existing) = get_run(connection, id)? else {
        return Ok(None);
    };
    let status = patch.status.clone().unwrap_or(existing.status);
    if !VALID_STATUSES.contains(&status.as_str()) {
        return Err(StoreError::InvalidStatus(status));
    }
    let score = patch.score.unwrap_or(existing.score);
    let rounds = patch.rounds.clone().unwrap_or(existing.rounds);
    let transcript_path = patch
        .transcript_path
        .clone()
        .unwrap_or(existing.transcript_path);
    let artifact_path = patch
        .artifact_path
        .clone()
        .unwrap_or(existing.artifact_path);
    let updated_at = patch.updated_at.unwrap_or(now_ms);

    connection.execute(
        "UPDATE critique_runs
            SET status = ?1, score = ?2, rounds_json = ?3,
                transcript_path = ?4, artifact_path = ?5, updated_at = ?6
          WHERE id = ?7",
        params![
            status,
            score,
            serialize_rounds(&rounds),
            transcript_path,
            artifact_path,
            updated_at,
            id,
        ],
    )?;
    get_run(connection, id)
}

/// 按项目列出一行行，最近更新的在前。
pub fn list_runs_by_project(
    connection: &Connection,
    project_id: &str,
) -> Result<Vec<CritiqueRunRow>, StoreError> {
    let sql =
        format!("SELECT {COLS} FROM critique_runs WHERE project_id = ?1 ORDER BY updated_at DESC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok(CritiqueRunRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                conversation_id: row.get(2)?,
                artifact_path: row.get(3)?,
                status: row.get(4)?,
                score: row.get(5)?,
                rounds: parse_rounds(&row.get::<_, String>(6)?),
                transcript_path: row.get(7)?,
                protocol_version: row.get::<_, i64>(8)? as u32,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE projects (id TEXT PRIMARY KEY);
                 CREATE TABLE conversations (id TEXT PRIMARY KEY);",
            )
            .expect("父表");
        // 上游有外键约束，测试里得先把项目行插上。
        connection
            .execute("INSERT INTO projects (id) VALUES ('p1')", [])
            .expect("项目行");
        init_schema(&connection).expect("建表");
        connection
    }

    fn sample(id: &str) -> CritiqueRunInsert {
        CritiqueRunInsert {
            id: id.to_string(),
            project_id: "p1".to_string(),
            conversation_id: None,
            artifact_path: None,
            status: "running".to_string(),
            score: None,
            rounds: None,
            transcript_path: None,
            protocol_version: 1,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    #[test]
    fn insert_then_read_round_trips() {
        let connection = memory();
        let row = insert_run(&connection, &sample("r1")).expect("插入");
        assert_eq!(row.id, "r1");
        assert_eq!(row.status, "running");
        assert_eq!(row.rounds, json!([]));
        assert_eq!(get_run(&connection, "r1").expect("读").unwrap(), row);
        assert_eq!(get_run(&connection, "nope").expect("读"), None);
    }

    #[test]
    fn invalid_status_is_rejected() {
        let connection = memory();
        let mut input = sample("r1");
        input.status = "bogus".to_string();
        match insert_run(&connection, &input) {
            Err(StoreError::InvalidStatus(status)) => assert_eq!(status, "bogus"),
            other => panic!("应当拒绝，实际 {other:?}"),
        }
    }

    #[test]
    fn update_refreshes_fields_and_updated_at() {
        let connection = memory();
        insert_run(&connection, &sample("r1")).expect("插入");
        let patch = CritiqueRunPatch {
            status: Some("shipped".to_string()),
            score: Some(Some(8.5)),
            rounds: Some(json!([{"n": 1, "composite": 8.5, "mustFix": 0, "decision": "ship"}])),
            artifact_path: Some(Some("/tmp/a.bin".to_string())),
            ..Default::default()
        };
        let row = update_run(&connection, "r1", &patch, 2_000)
            .expect("更新")
            .expect("存在");
        assert_eq!(row.status, "shipped");
        assert_eq!(row.score, Some(8.5));
        assert_eq!(row.artifact_path.as_deref(), Some("/tmp/a.bin"));
        assert_eq!(row.updated_at, 2_000);
        assert_eq!(
            update_run(&connection, "gone", &patch, 2_000).expect("更新"),
            None
        );
    }

    #[test]
    fn envelope_rounds_payload_is_readable() {
        let connection = memory();
        insert_run(&connection, &sample("r1")).expect("插入");
        // 老数据可能是信封格式，读的时候必须退化到 rounds 字段。
        connection
            .execute(
                "UPDATE critique_runs SET rounds_json = ?1 WHERE id = ?2",
                params![
                    r#"{"rounds":[{"n":2,"composite":9,"mustFix":1,"decision":"continue"}],"recoveryReason":"x"}"#,
                    "r1"
                ],
            )
            .expect("写");
        let row = get_run(&connection, "r1").expect("读").unwrap();
        assert_eq!(row.rounds[0]["n"], 2);
        // 坏 JSON 退化成空数组，不抛错。
        connection
            .execute(
                "UPDATE critique_runs SET rounds_json = 'not json' WHERE id = 'r1'",
                [],
            )
            .expect("写");
        let row = get_run(&connection, "r1").expect("读").unwrap();
        assert_eq!(row.rounds, json!([]));
    }

    #[test]
    fn list_orders_by_updated_at_desc() {
        let connection = memory();
        insert_run(&connection, &sample("old")).expect("插入");
        let mut newer = sample("new");
        newer.updated_at = 5_000;
        insert_run(&connection, &newer).expect("插入");
        let rows = list_runs_by_project(&connection, "p1").expect("列表");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "new");
        assert!(
            list_runs_by_project(&connection, "other")
                .expect("列表")
                .is_empty()
        );
    }
}
