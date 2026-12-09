//! 随包插件扫描（对齐 `apps/daemon/src/plugins/bundled.ts`）。
//!
//! 每次启动跑一遍，把 `plugins/_official/<tier>/<id>/` 下的插件 upsert 进
//! `installed_plugins`，并删除「本次镜像里已经不存在」的 bundled 行。
//!
//! 三条上游行为必须保住：
//!
//! 1. **根目录缺失不 prune**——打包问题不等于「所有随包插件都被删了」。
//! 2. **内容摘要决定时间戳是否刷新**——摘要不变就沿用旧的 `installedAt/updatedAt`，
//!    否则每次重启都会把整个目录的 `updatedAt` 刷成同一瞬间，首页「最新」排序塌掉。
//! 3. **strategy 包跳过且不进入 present**——它们是随包字节而不是普通插件，
//!    进了 present 就不会被 prune，会留下永久幽灵行。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use super::record::{self, InstalledPlugin, ResolveOptions};

/// 一次扫描的结果。
#[derive(Debug, Default, Clone)]
pub struct RegisterResult {
    /// 本次 upsert 的记录。
    pub registered: Vec<InstalledPlugin>,
    /// 因目录消失而被删掉的行 id。
    pub pruned: Vec<String>,
    /// 解析/命名告警（不致命）。
    pub warnings: Vec<String>,
}

/// 目录名必须是安全 id（`^[a-z0-9][a-z0-9._-]*$`，小写后判断）。
fn is_safe_folder_name(name: &str) -> bool {
    super::manifest::is_safe_manifest_name(&name.to_ascii_lowercase())
}

/// 随包插件的 marketplace 溯源（`server.ts` 里的常量映射）。
fn marketplace_provenance() -> (String, String) {
    (super::OFFICIAL_MARKETPLACE_ID.to_string(), "official".to_string())
}

/// 扫描随包根并写库（幂等）。
pub fn register_bundled_plugins(
    connection: &Connection,
    bundled_root: &Path,
) -> rusqlite::Result<RegisterResult> {
    let mut result = RegisterResult::default();
    let entries = match std::fs::read_dir(bundled_root) {
        Ok(entries) => entries,
        // 根目录不存在 = 打包问题，绝不 prune。
        Err(_) => return Ok(result),
    };

    // 本次镜像里「尝试过」的文件夹 id：prune 只认这个集合。
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for tier in entries.flatten() {
        if !tier.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let tier_path = tier.path();
        let tier_name = tier.file_name().to_string_lossy().to_string();
        // 形态 1：`<root>/<plugin-id>/open-design.json`
        if tier_path.join("open-design.json").is_file() {
            register_one(
                connection,
                &tier_path,
                &tier_name,
                &mut seen,
                &mut result,
            )?;
            continue;
        }
        // 形态 2：`<root>/<tier>/<plugin-id>/open-design.json`
        let Ok(inner) = std::fs::read_dir(&tier_path) else {
            continue;
        };
        let mut children: Vec<PathBuf> = inner
            .flatten()
            .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
            .map(|entry| entry.path())
            .filter(|path| path.join("open-design.json").is_file())
            .collect();
        // readdir 顺序因平台而异；排序让扫描结果可复现。
        children.sort();
        for folder in children {
            let folder_id = folder
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            register_one(connection, &folder, &folder_id, &mut seen, &mut result)?;
        }
    }

    result.pruned = prune_removed_bundled_plugins(connection, &seen)?;
    Ok(result)
}

/// 单个随包插件：解析 → 排除 strategy 包 → 摘要比对 → upsert。
fn register_one(
    connection: &Connection,
    folder: &Path,
    folder_id: &str,
    seen: &mut BTreeSet<String>,
    result: &mut RegisterResult,
) -> rusqlite::Result<()> {
    let safe_id = folder_id.to_ascii_lowercase();
    if !is_safe_folder_name(&safe_id) {
        result
            .warnings
            .push(format!("bundled folder name {folder_id} is not a safe id; skipped"));
        return Ok(());
    }

    let (marketplace_id, marketplace_trust) = marketplace_provenance();
    let options = ResolveOptions {
        source_kind: Some("bundled".to_string()),
        source: Some(folder.display().to_string()),
        trust: Some("bundled".to_string()),
        source_marketplace_id: Some(marketplace_id.clone()),
        marketplace_trust: Some(marketplace_trust),
        resolved_source: Some(folder.display().to_string()),
        ..ResolveOptions::default()
    };
    let (mut record, warnings) = match record::resolve_plugin_folder(folder, folder_id, &options) {
        Ok(outcome) => outcome,
        Err(error) => {
            // 目录还在但解析失败：不能当「已移除」删掉，只告警。
            seen.insert(safe_id.clone());
            result.warnings.push(format!(
                "bundled plugin {folder_id} failed to parse: {}",
                error.errors.join("; ")
            ));
            return Ok(());
        }
    };
    result.warnings.extend(warnings);

    if record::is_internal_bundled_strategy_v2(&record) {
        // strategy 包不进 present：既不注册，也会被 prune 掉历史幽灵行。
        return Ok(());
    }

    record.source_marketplace_entry_name = Some(format!(
        "{}/{}",
        super::OFFICIAL_ENTRY_PREFIX,
        record.id
    ));
    record.source_marketplace_entry_version = Some(record.version.clone());
    record.resolved_source = record.source_marketplace_id.clone().map(|_| record.source.clone());

    // 摘要未变 → 沿用旧时间戳（否则每次重启都刷「最近更新」）。
    let digest = digest_with_cache(connection, folder)?;
    let existing = record::get_installed_plugin(connection, &record.id)?;
    if let Some(existing) = &existing
        && record::bundled_content_digest(connection, &record.id)?.as_deref() == Some(digest.as_str())
    {
        record.installed_at = existing.installed_at;
        record.updated_at = existing.updated_at;
    }

    record::upsert_installed_plugin(connection, &record)?;
    record::set_bundled_content_digest(connection, &record.id, &digest)?;
    seen.insert(record.id.clone());
    result.registered.push(record);
    Ok(())
}

/// 删掉镜像里已不存在（且未在本次出现）的 bundled 行。
fn prune_removed_bundled_plugins(
    connection: &Connection,
    seen: &BTreeSet<String>,
) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        connection.prepare("SELECT id FROM installed_plugins WHERE source_kind = 'bundled'")?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut pruned = Vec::new();
    for id in ids {
        if seen.contains(&id) {
            continue;
        }
        record::delete_installed_plugin(connection, &id)?;
        pruned.push(id);
    }
    Ok(pruned)
}

/// 全树内容摘要：路径排序后 `路径\0内容\0` 逐个喂给 sha256。
///
/// 上游注释解释了为什么不用「manifest 相等」判断变更：`SKILL.md` 的正文
/// 不进 manifest 对象，只改散文也会被漏掉。
pub fn compute_content_digest(folder: &Path) -> String {
    let mut files: Vec<String> = Vec::new();
    collect_files(folder, folder, &mut files);
    files.sort();
    let mut hasher = Sha256::new();
    for relative in files {
        let absolute = folder.join(relative.split('/').collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR));
        let content = std::fs::read(&absolute).unwrap_or_default();
        hasher.update(relative.as_bytes());
        hasher.update([0u8]);
        hasher.update(&content);
        hasher.update([0u8]);
    }
    format!("{:x}", hasher.finalize())
}

/// 目录指纹：文件总字节 + 最新修改时间（纳秒）。
///
/// 只读元数据（6773 个文件 ≈ 毫秒级），不碰内容。
fn folder_stamp(folder: &Path) -> (u64, i64) {
    let mut files: Vec<String> = Vec::new();
    collect_files(folder, folder, &mut files);
    let mut total: u64 = 0;
    let mut newest: i64 = 0;
    for relative in files {
        let absolute = folder.join(relative.split('/').collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR));
        let Ok(metadata) = std::fs::metadata(&absolute) else {
            continue;
        };
        total += metadata.len();
        let stamp = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos() as i64)
            .unwrap_or(0);
        newest = newest.max(stamp);
    }
    (total, newest)
}

/// 带缓存的目录摘要（本地优化：上游每次启动重算）。
///
/// **不改变语义**：缓存只在（路径，总字节，最大 mtime）三者全部相同时命中；
/// 任何一面变化都回到 `compute_content_digest` 重算，因此不会漏掉内容修改。
/// 代价是“同一字节数、同一最大 mtime、内容不同”的极端情形会命中旧摘要——
/// 这在安装包与普通编辑场景下不会发生（写文件必然改 mtime）。
fn digest_with_cache(connection: &Connection, folder: &Path) -> rusqlite::Result<String> {
    let key = folder.display().to_string();
    let (bytes, mtime) = folder_stamp(folder);
    let cached: Option<String> = connection
        .query_row(
            "SELECT digest FROM bundled_digest_cache WHERE path = ?1 AND bytes = ?2 AND mtime = ?3",
            rusqlite::params![key, bytes as i64, mtime],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(digest) = cached {
        return Ok(digest);
    }
    let digest = compute_content_digest(folder);
    connection.execute(
        "INSERT INTO bundled_digest_cache (path, bytes, mtime, digest) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(path) DO UPDATE SET bytes = excluded.bytes, mtime = excluded.mtime, digest = excluded.digest",
        rusqlite::params![key, bytes as i64, mtime, digest],
    )?;
    Ok(digest)
}

/// 整棵树指纹：`(总字节, 最新 mtime, 插件个数)`。
///
/// 只读元数据，用来回答一个问题：「这棵随包树自上次扫描后有没有变？」
/// 没变就没必要重跑 478 个插件的解析 + 摘要 + upsert（实测约 8 秒）。
pub fn tree_stamp(root: &Path) -> (u64, i64, usize) {
    let mut total: u64 = 0;
    let mut newest: i64 = 0;
    let mut plugins: usize = 0;
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        let mut seen_manifest = false;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.file_name().is_some_and(|name| name == "open-design.json") {
                seen_manifest = true;
            }
            if let Ok(metadata) = entry.metadata() {
                total += metadata.len();
                let stamp = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_nanos() as i64)
                    .unwrap_or(0);
                newest = newest.max(stamp);
            }
        }
        if seen_manifest {
            plugins += 1;
        }
    }
    (total, newest, plugins)
}

/// 读回上次记录的树指纹；字节数或 mtime 不一致时返回 `None`。
///
/// 返回的是**上次实际注册的插件数**（不是目录数：目录里可能出现格式不对、被跳过、
/// 或被当成 strategy 包排除的文件夹，两者不等），调用方拿它与库里行数比对。
pub fn read_tree_stamp(
    connection: &Connection,
    root: &Path,
    stamp: &(u64, i64, usize),
) -> rusqlite::Result<Option<usize>> {
    let key = format!("ROOT:{}", root.display());
    let cached: Option<(i64, i64, String)> = connection
        .query_row(
            "SELECT bytes, mtime, digest FROM bundled_digest_cache WHERE path = ?1",
            rusqlite::params![key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((bytes, mtime, digest)) = cached else {
        return Ok(None);
    };
    if bytes as u64 != stamp.0 || mtime != stamp.1 {
        return Ok(None);
    }
    Ok(digest.parse::<usize>().ok())
}

/// 记录本次扫描时的树指纹与注册数（供下次启动跳过扫描）。
pub fn write_tree_stamp(
    connection: &Connection,
    root: &Path,
    stamp: &(u64, i64, usize),
    registered: usize,
) -> rusqlite::Result<()> {
    let key = format!("ROOT:{}", root.display());
    connection.execute(
        "INSERT INTO bundled_digest_cache (path, bytes, mtime, digest) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(path) DO UPDATE SET bytes = excluded.bytes, mtime = excluded.mtime, digest = excluded.digest",
        rusqlite::params![key, stamp.0 as i64, stamp.1, registered.to_string()],
    )?;
    Ok(())
}

/// 递归收集相对路径（统一用 `/`），与上游 `listFilesRecursive` 一致。
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file()
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::schema::ensure_schema;
    use serde_json::json;

    /// 造一个随包根：`<root>/<tier>/<id>/{open-design.json,SKILL.md?}`。
    fn make_plugin(root: &Path, tier: &str, id: &str, title: &str) {
        let dir = root.join(tier).join(id);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = json!({
            "specVersion": "1.0.0",
            "name": id,
            "title": title,
            "version": "0.1.0",
            "od": { "kind": "skill" }
        });
        std::fs::write(dir.join("open-design.json"), manifest.to_string()).unwrap();
    }

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        ensure_schema(&connection).expect("建表");
        connection
    }

    /// 扫描能注册、重跑幂等、目录消失会 prune、根缺失不 prune。
    #[test]
    fn registers_prunes_and_keeps_timestamps() {
        let temp = std::env::temp_dir().join(format!("od-plugins-{}", uuid::Uuid::new_v4()));
        let root = temp.join("_official");
        make_plugin(&root, "atoms", "atom-a", "Atom A");
        make_plugin(&root, "scenarios", "scenario-b", "Scenario B");

        let connection = memory();
        let first = register_bundled_plugins(&connection, &root).expect("首次扫描");
        assert_eq!(first.registered.len(), 2);
        let stored = record::list_installed_plugins(&connection, None).expect("列表");
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].source_kind, "bundled");
        assert_eq!(
            stored[0].source_marketplace_entry_name.as_deref(),
            Some("open-design/atom-a")
        );
        assert_eq!(stored[0].capabilities_granted, vec!["prompt:inject".to_string()]);

        // 内容未变 → 时间戳沿用。
        let before = stored[0].updated_at;
        std::thread::sleep(std::time::Duration::from_millis(5));
        let second = register_bundled_plugins(&connection, &root).expect("再次扫描");
        assert!(second.pruned.is_empty());
        let after = record::get_installed_plugin(&connection, "atom-a")
            .expect("查询")
            .expect("存在")
            .updated_at;
        assert_eq!(before, after);

        // 目录消失 → 该行被 prune。
        std::fs::remove_dir_all(root.join("atoms").join("atom-a")).unwrap();
        let third = register_bundled_plugins(&connection, &root).expect("第三次扫描");
        assert_eq!(third.pruned, vec!["atom-a".to_string()]);

        // 根缺失 → 不报错也不 prune。
        let fourth = register_bundled_plugins(&connection, &temp.join("missing")).expect("根缺失");
        assert!(fourth.pruned.is_empty());
        assert_eq!(record::list_installed_plugins(&connection, None).unwrap().len(), 1);

        std::fs::remove_dir_all(&temp).ok();
    }

    /// 内容摘要对路径与内容都敏感：改名或改字节都会变。
    #[test]
    fn content_digest_tracks_bytes_and_paths() {
        let temp = std::env::temp_dir().join(format!("od-digest-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp).unwrap();
        std::fs::write(temp.join("a.txt"), b"one").unwrap();
        let first = compute_content_digest(&temp);
        std::fs::write(temp.join("a.txt"), b"two").unwrap();
        let second = compute_content_digest(&temp);
        assert_ne!(first, second);
        std::fs::write(temp.join("b.txt"), b"two").unwrap();
        let third = compute_content_digest(&temp);
        assert_ne!(second, third);
        std::fs::remove_dir_all(&temp).ok();
    }
}
