//! 插件安装 / 卸载 / 升级（对齐 `apps/daemon/src/plugins/installer.ts` 的可落地部分）。
//!
//! 落盘位置：`<data>/plugins/<id>/`（上游 `registryRootsForDataDir().userPluginsRoot`）。
//!
//! **本轮支持**：
//!
//! | 来源 | 行为 |
//! | --- | --- |
//! | 本地目录 | 校验 → 复制到用户插件根 → upsert（`sourceKind='local'`，`trust='trusted'`） |
//! | 官方 / 社区目录条目 | 若对应插件已随包发布，直接以随包目录注册（**不联网**） |
//! | zip / 远程 git / 远程 archive | 返回 422 `unsupported_source`（需要解压或拉取依赖，本轮不做） |
//!
//! 卸载只允许非随包插件：随包插件由启动扫描器管理，删了下次启动又会回来。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;

use super::record::{self, InstalledPlugin, ResolveOptions};

/// 安装/卸载失败的原因（路由据此选状态码）。
#[derive(Debug, Clone)]
pub enum InstallError {
    /// 来源不受支持（zip / git / archive）。
    UnsupportedSource(String),
    /// 目录不存在、不是插件、或解析失败。
    Invalid(String),
    /// 插件不存在。
    NotFound(String),
    /// 不允许改动（随包插件）。
    Forbidden(String),
    /// 文件系统 / 数据库错误。
    Io(String),
}

impl InstallError {
    /// 供 HTTP 层判断状态码。
    pub fn message(&self) -> String {
        match self {
            Self::UnsupportedSource(text)
            | Self::Invalid(text)
            | Self::NotFound(text)
            | Self::Forbidden(text)
            | Self::Io(text) => text.clone(),
        }
    }
}

/// 用户插件根：`<data>/plugins`。
pub fn user_root(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins")
}

/// 递归复制目录（跳过符号链接，避免把外部内容拖进来）。
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let source = entry.path();
        let target = to.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

/// 从本地目录安装（`POST /api/plugins/upload-folder` 与 `install` 的 local 分支）。
pub fn install_from_local_folder(
    connection: &Connection,
    data_dir: &Path,
    folder: &Path,
) -> Result<InstalledPlugin, InstallError> {
    if !folder.is_dir() {
        return Err(InstallError::Invalid(format!(
            "plugin folder not found: {}",
            folder.display()
        )));
    }
    let folder_id = folder
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let options = ResolveOptions {
        source_kind: Some("local".to_string()),
        source: Some(folder.display().to_string()),
        trust: Some("trusted".to_string()),
        resolved_source: Some(folder.display().to_string()),
        ..ResolveOptions::default()
    };
    let (probe, _warnings) = record::resolve_plugin_folder(folder, &folder_id, &options)
        .map_err(|error| InstallError::Invalid(error.errors.join("; ")))?;

    let target = user_root(data_dir).join(&probe.id);
    if target.exists() {
        std::fs::remove_dir_all(&target).map_err(|error| InstallError::Io(error.to_string()))?;
    }
    copy_tree(folder, &target).map_err(|error| InstallError::Io(error.to_string()))?;

    // 装完以副本为根重新解析一次：`fsPath` 必须指向用户插件根，否则卸载会删错目录。
    let (installed, _) = record::resolve_plugin_folder(&target, &probe.id, &options)
        .map_err(|error| InstallError::Invalid(error.errors.join("; ")))?;
    record::upsert_installed_plugin(connection, &installed)
        .map_err(|error| InstallError::Io(error.to_string()))?;
    Ok(installed)
}

/// 以随包目录「登记」一个插件（目录条目点击安装 / 已随包但它们不在库里）。
pub fn install_from_bundled(
    connection: &Connection,
    bundled_root: &Path,
    plugin_ref: &str,
) -> Result<InstalledPlugin, InstallError> {
    // `plugin_ref` 可以是插件 id，也可以是市场条目名 `open-design/<id>`。
    let id = plugin_ref
        .rsplit('/')
        .next()
        .unwrap_or(plugin_ref)
        .to_string();
    let folder = find_bundled_folder(bundled_root, &id)
        .ok_or_else(|| InstallError::NotFound(format!("bundled plugin not found: {plugin_ref}")))?;
    let options = ResolveOptions {
        source_kind: Some("bundled".to_string()),
        source: Some(folder.display().to_string()),
        trust: Some("bundled".to_string()),
        source_marketplace_id: Some(super::OFFICIAL_MARKETPLACE_ID.to_string()),
        marketplace_trust: Some("official".to_string()),
        resolved_source: Some(folder.display().to_string()),
        ..ResolveOptions::default()
    };
    let (mut record, _) = record::resolve_plugin_folder(&folder, &id, &options)
        .map_err(|error| InstallError::Invalid(error.errors.join("; ")))?;
    // 与启动扫描器保持一致：目录条目的溯源字段也要补上。
    record.source_marketplace_entry_name = Some(format!(
        "{}/{}",
        super::OFFICIAL_ENTRY_PREFIX,
        record.id
    ));
    record.source_marketplace_entry_version = Some(record.version.clone());
    record::upsert_installed_plugin(connection, &record)
        .map_err(|error| InstallError::Io(error.to_string()))?;
    Ok(record)
}

/// 在随包根里按 id 找插件目录（`<root>/<tier>/<id>` 或 `<root>/<id>`）。
///
/// 目录名与 manifest 的 `name` **不保证一致**（如目录 `blog-post` 的 name 是
/// `example-blog-post`），所以目录名 miss 时再按 manifest 扫一遍。
fn find_bundled_folder(root: &Path, id: &str) -> Option<PathBuf> {
    if root.join(id).join("open-design.json").is_file() {
        return Some(root.join(id));
    }
    let entries = std::fs::read_dir(root).ok()?;
    let mut tiers: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let direct = entry.path().join(id);
        if direct.join("open-design.json").is_file() {
            return Some(direct);
        }
        tiers.push(entry.path());
    }
    // 退一步：逐个读 manifest 的 `name` 比对。
    for tier in tiers {
        let Ok(children) = std::fs::read_dir(&tier) else {
            continue;
        };
        for child in children.flatten() {
            let manifest = child.path().join("open-design.json");
            if !manifest.is_file() {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            if parsed.get("name").and_then(Value::as_str).map(str::to_ascii_lowercase)
                == Some(id.to_ascii_lowercase())
            {
                return Some(child.path());
            }
        }
    }
    None
}

/// 卸载：删行 + 删用户插件目录；随包插件不允许（由扫描器管理）。
pub fn uninstall(connection: &Connection, data_dir: &Path, id: &str) -> Result<(), InstallError> {
    let Some(record) = record::get_installed_plugin(connection, id)
        .map_err(|error| InstallError::Io(error.to_string()))?
    else {
        return Err(InstallError::NotFound("plugin not found".to_string()));
    };
    if record.source_kind == "bundled" {
        return Err(InstallError::Forbidden(
            "bundled plugins are managed by the daemon image and cannot be uninstalled".to_string(),
        ));
    }
    let folder = user_root(data_dir).join(&record.id);
    if folder.is_dir() {
        std::fs::remove_dir_all(&folder).map_err(|error| InstallError::Io(error.to_string()))?;
    }
    record::delete_installed_plugin(connection, &record.id)
        .map_err(|error| InstallError::Io(error.to_string()))?;
    Ok(())
}

/// 升级：重新从原来源解析一次（本地目录用落盘副本；随包插件用随包目录）。
pub fn upgrade(connection: &Connection, id: &str) -> Result<InstalledPlugin, InstallError> {
    let Some(existing) = record::get_installed_plugin(connection, id)
        .map_err(|error| InstallError::Io(error.to_string()))?
    else {
        return Err(InstallError::NotFound("plugin not found".to_string()));
    };
    let folder = PathBuf::from(&existing.fs_path);
    let (upgraded, _) = record::resolve_plugin_folder(
        &folder,
        &existing.id,
        &ResolveOptions {
            source_kind: Some(existing.source_kind.clone()),
            source: Some(existing.source.clone()),
            trust: Some(existing.trust.clone()),
            source_marketplace_id: existing.source_marketplace_id.clone(),
            marketplace_trust: existing.marketplace_trust.clone(),
            resolved_source: existing.resolved_source.clone(),
            ..ResolveOptions::default()
        },
    )
    .map_err(|error| InstallError::Invalid(error.errors.join("; ")))?;
    record::upsert_installed_plugin(connection, &upgraded)
        .map_err(|error| InstallError::Io(error.to_string()))?;
    Ok(upgraded)
}

/// 改信任档：`restricted` 收回到默认能力集，`trusted` 并入 manifest 要求的能力。
pub fn set_trust(
    connection: &Connection,
    id: &str,
    trust: &str,
) -> Result<InstalledPlugin, InstallError> {
    let Some(mut record) = record::get_installed_plugin(connection, id)
        .map_err(|error| InstallError::Io(error.to_string()))?
    else {
        return Err(InstallError::NotFound("plugin not found".to_string()));
    };
    record.trust = trust.to_string();
    record.capabilities_granted = super::trust::resolve_capabilities_granted(&record.manifest, trust);
    record.updated_at = record::now_ms();
    record::upsert_installed_plugin(connection, &record)
        .map_err(|error| InstallError::Io(error.to_string()))?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::schema::ensure_schema;
    use serde_json::json;

    /// 造一个插件目录。
    fn make_plugin(root: &Path, id: &str) {
        let dir = root.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("open-design.json"),
            json!({ "name": id, "version": "0.1.0", "od": { "kind": "skill" } }).to_string(),
        )
        .unwrap();
    }

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        ensure_schema(&connection).expect("建表");
        connection
    }

    /// 本地安装 → 落用户根 → 卸载；随包插件卸载被拒绝。
    #[test]
    fn installs_uninstalls_and_protects_bundled() {
        let temp = std::env::temp_dir().join(format!("od-install-{}", uuid::Uuid::new_v4()));
        let source = temp.join("src");
        let data = temp.join("data");
        make_plugin(&source, "demo-skill");
        let connection = memory();

        let installed = install_from_local_folder(&connection, &data, &source.join("demo-skill"))
            .expect("安装");
        assert_eq!(installed.id, "demo-skill");
        assert_eq!(installed.source_kind, "local");
        assert_eq!(installed.trust, "trusted");
        assert!(installed.fs_path.contains("plugins"));
        assert!(user_root(&data).join("demo-skill").join("open-design.json").is_file());

        uninstall(&connection, &data, "demo-skill").expect("卸载");
        assert!(record::get_installed_plugin(&connection, "demo-skill").unwrap().is_none());
        assert!(!user_root(&data).join("demo-skill").exists());

        // 随包插件：插一行 bundled，卸载必须被拒。
        let mut bundled = installed.clone();
        bundled.id = "bundled-one".to_string();
        bundled.source_kind = "bundled".to_string();
        record::upsert_installed_plugin(&connection, &bundled).unwrap();
        let error = uninstall(&connection, &data, "bundled-one").expect_err("应拒绝");
        assert!(matches!(error, InstallError::Forbidden(_)));

        std::fs::remove_dir_all(&temp).ok();
    }

    /// 信任档变化会重算能力集。
    #[test]
    fn trust_changes_capabilities() {
        let connection = memory();
        let record = InstalledPlugin {
            id: "p".to_string(),
            title: "P".to_string(),
            version: "1.0.0".to_string(),
            source_kind: "local".to_string(),
            source: "x".to_string(),
            pinned_ref: None,
            source_digest: None,
            source_marketplace_id: None,
            source_marketplace_entry_name: None,
            source_marketplace_entry_version: None,
            marketplace_trust: None,
            resolved_source: None,
            resolved_ref: None,
            manifest_digest: None,
            archive_integrity: None,
            trust: "trusted".to_string(),
            capabilities_granted: vec!["prompt:inject".to_string()],
            manifest: json!({ "name": "p", "version": "1.0.0", "od": { "context": { "mcp": [{ "name": "fs" }] } } }),
            fs_path: "x".to_string(),
            installed_at: 1,
            updated_at: 1,
        };
        record::upsert_installed_plugin(&connection, &record).unwrap();
        let restricted = set_trust(&connection, "p", "restricted").unwrap();
        assert_eq!(restricted.capabilities_granted, vec!["prompt:inject"]);
        let trusted = set_trust(&connection, "p", "trusted").unwrap();
        assert!(trusted.capabilities_granted.contains(&"mcp:fs".to_string()));
    }
}
