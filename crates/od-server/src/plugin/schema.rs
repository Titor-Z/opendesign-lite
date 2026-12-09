//! 插件域建表（照抄上游 `apps/daemon/src/plugins/persistence.ts` 的 DDL）。
//!
//! 只建本轮真正读写的三张：`installed_plugins`、`plugin_marketplaces`、
//! `applied_plugin_snapshots`。上游同文件里的 `run_devloop_iterations`、
//! `genui_surfaces`、`skill_plugin_candidates` 属于 devloop / GenUI / 候选插件中台，
//! 本轮没有消费方，不建空表（见 `rust/SURFACE.md` 的「不做空数组占位」原则）。

use rusqlite::Connection;

/// 插件域 DDL 原文。
pub const PLUGIN_DDL: &str = r#"
    CREATE TABLE IF NOT EXISTS installed_plugins (
      id                   TEXT PRIMARY KEY,
      title                TEXT NOT NULL,
      version              TEXT NOT NULL,
      source_kind          TEXT NOT NULL,
      source               TEXT NOT NULL,
      pinned_ref           TEXT,
      source_digest        TEXT,
      source_marketplace_id TEXT,
      source_marketplace_entry_name TEXT,
      source_marketplace_entry_version TEXT,
      marketplace_trust    TEXT,
      resolved_source      TEXT,
      resolved_ref         TEXT,
      manifest_digest      TEXT,
      archive_integrity    TEXT,
      trust                TEXT NOT NULL,
      capabilities_granted TEXT NOT NULL,
      manifest_json        TEXT NOT NULL,
      fs_path              TEXT NOT NULL,
      installed_at         INTEGER NOT NULL,
      updated_at           INTEGER NOT NULL
    );

    CREATE INDEX IF NOT EXISTS idx_installed_plugins_source_kind
      ON installed_plugins(source_kind);

    CREATE TABLE IF NOT EXISTS plugin_marketplaces (
      id            TEXT PRIMARY KEY,
      url           TEXT NOT NULL,
      spec_version  TEXT NOT NULL DEFAULT '1.0.0',
      version       TEXT NOT NULL DEFAULT '0.0.0',
      trust         TEXT NOT NULL,
      manifest_json TEXT NOT NULL,
      added_at      INTEGER NOT NULL,
      refreshed_at  INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS applied_plugin_snapshots (
      id                       TEXT PRIMARY KEY,
      project_id               TEXT NOT NULL,
      conversation_id          TEXT,
      run_id                   TEXT,
      plugin_id                TEXT NOT NULL,
      plugin_spec_version      TEXT NOT NULL DEFAULT '1.0.0',
      plugin_version           TEXT NOT NULL,
      manifest_source_digest   TEXT NOT NULL,
      strategy_json            TEXT,
      source_marketplace_id    TEXT,
      source_marketplace_entry_name TEXT,
      source_marketplace_entry_version TEXT,
      marketplace_trust        TEXT,
      resolved_source          TEXT,
      resolved_ref             TEXT,
      archive_integrity        TEXT,
      pinned_ref               TEXT,
      task_kind                TEXT NOT NULL,
      inputs_json              TEXT NOT NULL,
      resolved_context_json    TEXT NOT NULL,
      craft_requires_json      TEXT NOT NULL DEFAULT '[]',
      pipeline_json            TEXT,
      genui_surfaces_json      TEXT NOT NULL DEFAULT '[]',
      capabilities_granted     TEXT NOT NULL,
      capabilities_required    TEXT NOT NULL DEFAULT '[]',
      assets_staged_json       TEXT NOT NULL,
      connectors_required_json TEXT NOT NULL DEFAULT '[]',
      connectors_resolved_json TEXT NOT NULL DEFAULT '[]',
      mcp_servers_json         TEXT NOT NULL DEFAULT '[]',
      plugin_title             TEXT,
      plugin_description       TEXT,
      query_text               TEXT,
      status                   TEXT NOT NULL DEFAULT 'fresh',
      applied_at               INTEGER NOT NULL,
      expires_at               INTEGER,
      FOREIGN KEY (project_id)      REFERENCES projects(id)      ON DELETE CASCADE,
      FOREIGN KEY (conversation_id) REFERENCES conversations(id) ON DELETE SET NULL
    );

    CREATE INDEX IF NOT EXISTS idx_snapshots_project ON applied_plugin_snapshots(project_id);
    CREATE INDEX IF NOT EXISTS idx_snapshots_run     ON applied_plugin_snapshots(run_id);
    CREATE INDEX IF NOT EXISTS idx_snapshots_plugin  ON applied_plugin_snapshots(plugin_id, plugin_version);

    -- 本地新增（上游无此表）：随包插件内容摘要缓存。
    -- 为什么需要：每次启动重算 478 个插件目录（约 149 MB）的 sha256 要 10 秒，
    -- 而启动耗时直接决定窗口多久能出图。缓存键是（路径，总字节，最大 mtime），
    -- 三者任一变化就重算——所以安装器改写 mtime 只会让第一次启动慢一次。
    CREATE TABLE IF NOT EXISTS bundled_digest_cache (
      path   TEXT PRIMARY KEY,
      bytes  INTEGER NOT NULL,
      mtime  INTEGER NOT NULL,
      digest TEXT NOT NULL
    );

    ALTER TABLE installed_plugins ADD COLUMN bundled_content_digest TEXT;
"#;

/// 建表：主 DDL 幂等，`bundled_content_digest` 是后加的列，单独容错。
pub fn ensure_schema(connection: &Connection) -> Result<(), rusqlite::Error> {
    let mut batch = String::new();
    let mut alterations: Vec<String> = Vec::new();
    for statement in PLUGIN_DDL.split(';') {
        let trimmed = statement.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("ALTER TABLE") {
            alterations.push(trimmed.to_string());
            continue;
        }
        batch.push_str(trimmed);
        batch.push_str(";\n");
    }
    connection.execute_batch(&batch)?;
    // 后加的列：必须在建表之后跑，已存在就跳过。
    for statement in alterations {
        if let Err(error) = connection.execute(&statement, []) {
            if !error.to_string().contains("duplicate column name") {
                return Err(error);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 三张表 + 一个后加列都能建出来，且重复建不报错。
    #[test]
    fn creates_tables_idempotently() {
        let connection = Connection::open_in_memory().expect("内存库");
        ensure_schema(&connection).expect("第一次");
        ensure_schema(&connection).expect("第二次");
        for table in [
            "installed_plugins",
            "plugin_marketplaces",
            "applied_plugin_snapshots",
        ] {
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("查询");
            assert_eq!(count, 1, "缺少表 {table}");
        }
        let columns: Vec<String> = connection
            .prepare("PRAGMA table_info(installed_plugins)")
            .expect("pragma")
            .query_map([], |row| row.get::<_, String>(1))
            .expect("查询")
            .collect::<Result<_, _>>()
            .expect("收集");
        assert!(columns.contains(&"bundled_content_digest".to_string()));
    }
}
