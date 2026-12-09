//! 全库初始化：核心 DDL + 评审表，一次建好。
//!
//! 上游的建表分散在 `db.ts` 的 `migrate()` 与十几个模块的 `migrateXxx()` 里。
//! 我们按「一次建全」的方式组合起来，避免每条路由各自补表——那是补不完的债。

use rusqlite::Connection;

use crate::schema::{COLUMN_MIGRATIONS, CORE_DDL};
use crate::store::init_schema as init_critique_schema;

/// 初始化数据库：核心表 + 评审表。幂等。
pub fn init_database(connection: &Connection) -> Result<(), rusqlite::Error> {
    connection.execute_batch(CORE_DDL)?;
    // 补列：上游这些列是后来 ALTER 加上去的，主 DDL 里没有。
    // 重复执行必须安全（"duplicate column name" 当作已存在）。
    for statement in COLUMN_MIGRATIONS {
        if let Err(error) = connection.execute(statement, []) {
            let message = error.to_string();
            if !message.contains("duplicate column name") {
                return Err(error);
            }
        }
    }
    // 评审表由 `store` 模块自己维护（它是逐条对照上游 DDL 写死的）。
    init_critique_schema(connection).map_err(|error| match error {
        crate::store::StoreError::Sqlite(inner) => inner,
        other => rusqlite::Error::InvalidParameterName(other.to_string()),
    })?;
    // 页签两张表（上游 `migrate()` 里的 tabs / tabs_state）。
    crate::tabs::ensure_schema(connection)?;
    // 插件域三张表（上游 `plugins/persistence.ts` 的 `migratePlugins`）。
    crate::plugin::schema::ensure_schema(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::CORE_TABLES;

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        init_database(&connection).expect("初始化");
        connection
    }

    #[test]
    fn every_core_table_exists_after_init() {
        let connection = memory();
        for table in CORE_TABLES {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("查询");
            assert_eq!(count, 1, "缺少表 {table}");
        }
    }

    #[test]
    fn critique_table_also_exists() {
        let connection = memory();
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='critique_runs'",
                [],
                |row| row.get(0),
            )
            .expect("查询");
        assert_eq!(count, 1);
    }

    #[test]
    fn init_is_idempotent() {
        let connection = memory();
        init_database(&connection).expect("第二次初始化");
        init_database(&connection).expect("第三次初始化");
    }

    #[test]
    fn key_columns_match_upstream() {
        let connection = memory();
        // 抽查三张高频表的列，少一列就会让对应路由静默返回错误数据。
        let columns = |table: &str| {
            let mut statement = connection
                .prepare(&format!("PRAGMA table_info({table})"))
                .expect("pragma");
            statement
                .query_map([], |row| row.get::<_, String>(1))
                .expect("查询")
                .collect::<Result<Vec<_>, _>>()
                .expect("收集")
        };

        assert!(columns("projects").contains(&"metadata_json".to_string()));
        assert!(columns("conversations").contains(&"session_mode".to_string()));
        let message_columns = columns("messages");
        for expected in [
            "events_json",
            "run_status",
            "started_at",
            "ended_at",
            "position",
        ] {
            assert!(
                message_columns.contains(&expected.to_string()),
                "messages 缺少列 {expected}"
            );
        }
    }
}
