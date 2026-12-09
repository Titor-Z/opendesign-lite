//! 一次性迁移：把旧管理目录（`<data>/projects/<id>`）里的项目搬到新默认根
//! （`$HOME/opendesign`，见 `paths` 模块）。
//!
//! 为什么需要：本轮把默认根从「数据目录下」改成「用户主目录下」。不迁移的话，
//! 老项目在界面上会「文件全部消失」——数据还在旧目录里，只是解析路径变了。
//!
//! 三条硬约束（都是踩过的坑）：
//! 1. **幂等**：每次启动都跑，已迁移过的项目必须直接跳过；
//! 2. **不覆盖**：目标目录已存在时不合并、不删除任何一边，只记日志；
//! 3. **不阻断启动**：单个项目失败只告警，服务照常起。
//!
//! 迁移成功后把 `metadata.baseDir` 写回数据库，这样解析不再依赖「猜测」。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;

/// 迁移结果统计（用于日志与测试断言）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    /// 真正搬过去的项目数。
    pub moved: usize,
    /// 已经就位、无需动作的项目数。
    pub skipped: usize,
    /// 因冲突/异常未迁移的项目 id 与原因。
    pub failures: Vec<(String, String)>,
}

/// 执行迁移。`data_dir` 是数据目录（旧根为 `<data>/projects`），
/// `new_root` 是新默认根（由调用方给，测试可传临时目录，避免写真实 HOME）。
pub fn migrate_managed_projects_to(
    connection: &Connection,
    data_dir: &Path,
    new_root: &Path,
) -> Result<MigrationReport, rusqlite::Error> {
    let old_root = data_dir.join("projects");
    let mut report = MigrationReport::default();

    let projects = crate::projects::list_projects(connection)?;
    for project in projects {
        // 已有 baseDir 的项目已经在外面（或已经迁移过），不动。
        let has_base_dir = project
            .metadata
            .as_ref()
            .and_then(|value| value.get("baseDir"))
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty());
        if has_base_dir {
            report.skipped += 1;
            continue;
        }
        let source = old_root.join(&project.id);
        let target = new_root.join(&project.id);
        if !source.is_dir() {
            // 旧目录不存在：要么项目本来就没文件，要么已经迁移过。
            report.skipped += 1;
            continue;
        }
        if target.exists() {
            report.failures.push((
                project.id.clone(),
                format!("target already exists: {}", target.display()),
            ));
            continue;
        }
        match move_directory(&source, &target) {
            Ok(()) => {
                stamp_base_dir(connection, &project.id, &target, project.metadata.as_ref())?;
                report.moved += 1;
            }
            Err(error) => report.failures.push((project.id.clone(), error)),
        }
    }

    Ok(report)
}

/// 便捷封装：新根取 `paths::managed_projects_root`（生产路径）。
pub fn migrate_managed_projects(
    connection: &Connection,
    data_dir: &Path,
) -> Result<MigrationReport, rusqlite::Error> {
    let new_root = crate::paths::managed_projects_root(data_dir);
    migrate_managed_projects_to(connection, data_dir, &new_root)
}

/// 旧根（供删除边界判断与测试使用）。
pub fn legacy_root(data_dir: &Path) -> PathBuf {
    data_dir.join("projects")
}

/// 优先 `rename`（同卷瞬时完成）；跨卷失败时退回复制 + 删除。
fn move_directory(source: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        return Err(format!("create target parent failed: {error}"));
    }
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(rename_error) => {
            // Windows 跨卷 rename 会失败（ERROR_NOT_SAME_DEVICE）。
            copy_directory(source, target).map_err(|copy_error| {
                format!("rename failed ({rename_error}); copy failed ({copy_error})")
            })?;
            std::fs::remove_dir_all(source)
                .map_err(|error| format!("copied but source cleanup failed: {error}"))?;
            Ok(())
        }
    }
}

/// 递归复制目录（不跟随符号链接，避免把外部树整棵拖进来）。
fn copy_directory(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let destination = target.join(entry.file_name());
        if file_type.is_dir() {
            copy_directory(&entry.path(), &destination)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &destination)?;
        }
        // 符号链接等其它类型跳过：迁移只负责「项目自己的文件」。
    }
    Ok(())
}

/// 把迁移后的绝对路径写进 `metadata.baseDir`（保留其它键）。
fn stamp_base_dir(
    connection: &Connection,
    project_id: &str,
    target: &Path,
    metadata: Option<&Value>,
) -> Result<(), rusqlite::Error> {
    let mut record = match metadata {
        Some(Value::Object(map)) => map.clone(),
        _ => serde_json::Map::new(),
    };
    let path = crate::app_config::normalize_absolute_path(target)
        .unwrap_or_else(|| target.to_string_lossy().to_string());
    record.insert("baseDir".to_string(), Value::String(path));
    let text = Value::Object(record).to_string();
    connection.execute(
        "UPDATE projects SET metadata_json = ?2 WHERE id = ?1",
        rusqlite::params![project_id, text],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_init::init_database;

    /// 目标根用临时目录：测试不能碰真实 HOME（否则互相污染）。
    fn setup(name: &str) -> (Connection, PathBuf, PathBuf) {
        let data = std::env::temp_dir().join(format!("od-migrate-{name}"));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).expect("目录");
        let new_root = data.join("new-root");
        let connection = Connection::open_in_memory().expect("内存库");
        init_database(&connection).expect("建表");
        connection
            .execute(
                "INSERT INTO projects (id, name, created_at, updated_at) VALUES ('p1', 'old', 0, 0)",
                [],
            )
            .expect("项目");
        (connection, data, new_root)
    }

    #[test]
    fn moves_legacy_directory_and_stamps_base_dir() {
        let (connection, data, new_root) = setup("move");
        let old = data.join("projects").join("p1");
        std::fs::create_dir_all(&old).expect("旧目录");
        std::fs::write(old.join("index.html"), "<h1>x</h1>").expect("写");

        let report = migrate_managed_projects_to(&connection, &data, &new_root).expect("迁移");
        assert_eq!(report.moved, 1, "应当搬一个：{report:?}");
        assert!(!old.exists(), "旧目录应已消失");

        let new_dir = new_root.join("p1");
        assert!(new_dir.join("index.html").is_file(), "文件应跟着走");

        let project = crate::projects::get_project(&connection, "p1")
            .expect("查询")
            .expect("存在");
        assert!(
            project
                .metadata
                .as_ref()
                .and_then(|m| m.get("baseDir"))
                .is_some(),
            "应写回 baseDir"
        );
    }

    #[test]
    fn second_run_is_a_noop() {
        let (connection, data, new_root) = setup("idempotent");
        let old = data.join("projects").join("p1");
        std::fs::create_dir_all(&old).expect("旧目录");
        std::fs::write(old.join("a.txt"), "x").expect("写");

        let first = migrate_managed_projects_to(&connection, &data, &new_root).expect("第一次");
        assert_eq!(first.moved, 1);
        let second = migrate_managed_projects_to(&connection, &data, &new_root).expect("第二次");
        assert_eq!(second.moved, 0, "第二次不应再搬：{second:?}");
    }

    #[test]
    fn never_overwrites_existing_target() {
        let (connection, data, new_root) = setup("conflict");
        let old = data.join("projects").join("p1");
        std::fs::create_dir_all(&old).expect("旧目录");
        std::fs::write(old.join("old.txt"), "old").expect("写");
        let new_dir = new_root.join("p1");
        std::fs::create_dir_all(&new_dir).expect("新目录");
        std::fs::write(new_dir.join("keep.txt"), "keep").expect("写");

        let report = migrate_managed_projects_to(&connection, &data, &new_root).expect("迁移");
        assert_eq!(report.moved, 0);
        assert_eq!(report.failures.len(), 1);
        assert!(new_dir.join("keep.txt").is_file(), "目标目录不能被覆盖");
        assert!(old.join("old.txt").is_file(), "源目录不能被删");
    }
}
