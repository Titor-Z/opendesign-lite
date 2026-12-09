//! 一条已装插件记录的解析与持久化（对齐 `apps/daemon/src/plugins/registry.ts`
//! 的 `resolvePluginFolder` / `rowToInstalledPlugin` / `upsertInstalledPlugin` /
//! `listInstalledPlugins`）。
//!
//! 字段顺序即 JSON 输出顺序：上游 `rowToInstalledPlugin` 按固定顺序构造对象，
//! 空值用 `undefined`（JSON 里整键消失），所以这里用 `skip_serializing_if`。

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};

use super::manifest::{self, ParseResult};

/// 一条已装插件记录。
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InstalledPlugin {
    pub id: String,
    pub title: String,
    pub version: String,
    #[serde(rename = "sourceKind")]
    pub source_kind: String,
    pub source: String,
    #[serde(rename = "pinnedRef", skip_serializing_if = "Option::is_none")]
    pub pinned_ref: Option<String>,
    #[serde(rename = "sourceDigest", skip_serializing_if = "Option::is_none")]
    pub source_digest: Option<String>,
    #[serde(rename = "sourceMarketplaceId", skip_serializing_if = "Option::is_none")]
    pub source_marketplace_id: Option<String>,
    #[serde(
        rename = "sourceMarketplaceEntryName",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_marketplace_entry_name: Option<String>,
    #[serde(
        rename = "sourceMarketplaceEntryVersion",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_marketplace_entry_version: Option<String>,
    #[serde(rename = "marketplaceTrust", skip_serializing_if = "Option::is_none")]
    pub marketplace_trust: Option<String>,
    #[serde(rename = "resolvedSource", skip_serializing_if = "Option::is_none")]
    pub resolved_source: Option<String>,
    #[serde(rename = "resolvedRef", skip_serializing_if = "Option::is_none")]
    pub resolved_ref: Option<String>,
    #[serde(rename = "manifestDigest", skip_serializing_if = "Option::is_none")]
    pub manifest_digest: Option<String>,
    #[serde(rename = "archiveIntegrity", skip_serializing_if = "Option::is_none")]
    pub archive_integrity: Option<String>,
    pub trust: String,
    #[serde(rename = "capabilitiesGranted")]
    pub capabilities_granted: Vec<String>,
    pub manifest: Value,
    #[serde(rename = "fsPath")]
    pub fs_path: String,
    #[serde(rename = "installedAt")]
    pub installed_at: i64,
    #[serde(rename = "updatedAt")]
    pub updated_at: i64,
}

/// `resolvePluginFolder` 的可选输入（只有 installer 会传满）。
#[derive(Debug, Clone, Default)]
pub struct ResolveOptions {
    pub source_kind: Option<String>,
    pub source: Option<String>,
    pub pinned_ref: Option<String>,
    pub trust: Option<String>,
    pub capabilities_granted: Option<Vec<String>>,
    pub source_marketplace_id: Option<String>,
    pub source_marketplace_entry_name: Option<String>,
    pub source_marketplace_entry_version: Option<String>,
    pub marketplace_trust: Option<String>,
    pub resolved_source: Option<String>,
    pub resolved_ref: Option<String>,
    pub manifest_digest: Option<String>,
    pub archive_integrity: Option<String>,
}

/// 解析失败（错误已按 `路径: 说明` 汇总）。
#[derive(Debug, Clone)]
pub struct ResolveError {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// 把一个插件目录解析成记录（纯文件读取，不写库）。
pub fn resolve_plugin_folder(
    folder: &Path,
    folder_id: &str,
    options: &ResolveOptions,
) -> Result<(InstalledPlugin, Vec<String>), ResolveError> {
    let mut warnings: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    if !folder.is_dir() {
        return Err(ResolveError {
            errors: vec![format!("Plugin path is not a directory: {}", folder.display())],
            warnings,
        });
    }

    let mut sidecar: Option<Value> = None;
    let sidecar_path = folder.join("open-design.json");
    if sidecar_path.is_file() {
        match std::fs::read_to_string(&sidecar_path) {
            Ok(raw) => match manifest::parse_manifest(&raw) {
                Ok(parsed) => sidecar = Some(parsed),
                Err(mut issues) => {
                    issues.iter_mut().for_each(|issue| {
                        *issue = format!("open-design.json: {issue}");
                    });
                    errors.append(&mut issues);
                }
            },
            Err(error) => errors.push(format!("open-design.json: {error}")),
        }
    }

    let mut adapters: Vec<Value> = Vec::new();
    let skill_path = folder.join("SKILL.md");
    if skill_path.is_file() {
        match std::fs::read_to_string(&skill_path) {
            Ok(raw) => {
                let (adapted, mut skill_warnings) = manifest::adapt_agent_skill(&raw, folder_id);
                warnings.append(&mut skill_warnings);
                adapters.push(adapted);
            }
            Err(error) => warnings.push(format!("SKILL.md: {error}")),
        }
    }
    let claude_path = folder.join(".claude-plugin").join("plugin.json");
    if claude_path.is_file() {
        match std::fs::read_to_string(&claude_path) {
            Ok(raw) => match parse_claude_plugin(&raw) {
                Ok((adapted, mut claude_warnings)) => {
                    warnings.append(&mut claude_warnings);
                    adapters.push(adapted);
                }
                Err(mut issues) => errors.append(&mut issues),
            },
            Err(error) => warnings.push(format!(".claude-plugin/plugin.json: {error}")),
        }
    }

    if sidecar.is_none() && adapters.is_empty() {
        errors.push(format!(
            "Plugin folder contains no SKILL.md, no .claude-plugin/plugin.json, and no open-design.json: {}",
            folder.display()
        ));
        return Err(ResolveError { errors, warnings });
    }

    let merged = manifest::merge_manifests(sidecar, adapters);
    // 合并结果直接使用：上游只做 `validateSafe`，不再重排键序。
    if let Err(mut issues) = manifest::validate_manifest(&merged) {
        errors.append(&mut issues);
        return Err(ResolveError { errors, warnings });
    }
    let manifest = merged;
    if !errors.is_empty() {
        return Err(ResolveError { errors, warnings });
    }

    let now = now_ms();
    let id = manifest
        .get("name")
        .and_then(Value::as_str)
        .map(|name| name.to_lowercase())
        .unwrap_or_else(|| folder_id.to_lowercase());
    let source_kind = options
        .source_kind
        .clone()
        .unwrap_or_else(|| "local".to_string());
    let trust = options
        .trust
        .clone()
        .unwrap_or_else(|| super::trust::default_trust_for_source_kind(&source_kind).to_string());
    let capabilities_granted = options
        .capabilities_granted
        .clone()
        .unwrap_or_else(|| super::trust::resolve_capabilities_granted(&manifest, &trust));
    let title = manifest
        .get("title")
        .and_then(Value::as_str)
        .or_else(|| manifest.get("name").and_then(Value::as_str))
        .unwrap_or(&id)
        .to_string();
    let version = manifest
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .to_string();

    Ok((
        InstalledPlugin {
            id,
            title,
            version,
            source_kind,
            source: options
                .source
                .clone()
                .unwrap_or_else(|| folder.display().to_string()),
            pinned_ref: options.pinned_ref.clone(),
            source_digest: None,
            source_marketplace_id: options.source_marketplace_id.clone(),
            source_marketplace_entry_name: options.source_marketplace_entry_name.clone(),
            source_marketplace_entry_version: options.source_marketplace_entry_version.clone(),
            marketplace_trust: options.marketplace_trust.clone(),
            resolved_source: options.resolved_source.clone(),
            resolved_ref: options.resolved_ref.clone(),
            manifest_digest: options.manifest_digest.clone(),
            archive_integrity: options.archive_integrity.clone(),
            trust,
            capabilities_granted,
            manifest,
            fs_path: folder.display().to_string(),
            installed_at: now,
            updated_at: now,
        },
        warnings,
    ))
}

/// `.claude-plugin/plugin.json` → manifest（本轮 0 个随包插件使用，最小实现）。
fn parse_claude_plugin(raw: &str) -> Result<(Value, Vec<String>), Vec<String>> {
    let parsed: Value = serde_json::from_str(raw)
        .map_err(|error| vec![format!(".claude-plugin/plugin.json: {error}")])?;
    let mut value = parsed;
    if let Value::Object(object) = &mut value {
        object.insert(
            "compat".to_string(),
            json!({ "claudePlugins": [{ "path": "./.claude-plugin/plugin.json" }] }),
        );
    }
    Ok((value, Vec::new()))
}

/// 现在（毫秒）。
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// 写库（`ON CONFLICT(id) DO UPDATE`，与上游同列集合）。
pub fn upsert_installed_plugin(connection: &Connection, record: &InstalledPlugin) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO installed_plugins (
            id, title, version, source_kind, source, pinned_ref, source_digest,
            source_marketplace_id, source_marketplace_entry_name,
            source_marketplace_entry_version, marketplace_trust, resolved_source,
            resolved_ref, manifest_digest, archive_integrity, trust,
            capabilities_granted, manifest_json, fs_path, installed_at, updated_at
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)
        ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            version = excluded.version,
            source_kind = excluded.source_kind,
            source = excluded.source,
            pinned_ref = excluded.pinned_ref,
            source_digest = excluded.source_digest,
            source_marketplace_id = excluded.source_marketplace_id,
            source_marketplace_entry_name = excluded.source_marketplace_entry_name,
            source_marketplace_entry_version = excluded.source_marketplace_entry_version,
            marketplace_trust = excluded.marketplace_trust,
            resolved_source = excluded.resolved_source,
            resolved_ref = excluded.resolved_ref,
            manifest_digest = excluded.manifest_digest,
            archive_integrity = excluded.archive_integrity,
            trust = excluded.trust,
            capabilities_granted = excluded.capabilities_granted,
            manifest_json = excluded.manifest_json,
            fs_path = excluded.fs_path,
            updated_at = excluded.updated_at",
        params![
            record.id,
            record.title,
            record.version,
            record.source_kind,
            record.source,
            record.pinned_ref,
            record.source_digest,
            record.source_marketplace_id,
            record.source_marketplace_entry_name,
            record.source_marketplace_entry_version,
            record.marketplace_trust,
            record.resolved_source,
            record.resolved_ref,
            record.manifest_digest,
            record.archive_integrity,
            record.trust,
            serde_json::to_string(&record.capabilities_granted).unwrap_or_else(|_| "[]".to_string()),
            serde_json::to_string(&record.manifest).unwrap_or_else(|_| "{}".to_string()),
            record.fs_path,
            record.installed_at,
            record.updated_at,
        ],
    )?;
    Ok(())
}

/// 按 id 取一条记录。
pub fn get_installed_plugin(connection: &Connection, id: &str) -> rusqlite::Result<Option<InstalledPlugin>> {
    let row = connection
        .query_row(
            "SELECT * FROM installed_plugins WHERE id = ?1",
            [id],
            row_to_record,
        )
        .optional()?;
    Ok(row)
}

/// 全部记录，按 `title` 升序（上游 `ORDER BY title ASC`）。
///
/// `scope == None` 表示「不过滤」（CLI/内部调用）；`Some(workspace_id)` 是 HTTP 读数，
/// 其中随包插件恒可见，用户插件要过 workspace 可见性（本轮本机无工作区，等于不过滤）。
pub fn list_installed_plugins(
    connection: &Connection,
    scope: Option<&str>,
) -> rusqlite::Result<Vec<InstalledPlugin>> {
    let mut statement = connection.prepare("SELECT * FROM installed_plugins ORDER BY title ASC")?;
    let rows = statement
        .query_map([], row_to_record)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter(|record| !is_internal_bundled_strategy_v2(record))
        .filter(|record| plugin_visible_from_workspace(record, scope))
        .collect())
}

/// 删一条记录（返回是否真的删到了）。
pub fn delete_installed_plugin(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    let affected = connection.execute("DELETE FROM installed_plugins WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

/// 取内容摘要（随包插件的「是否变更」判据）。
pub fn bundled_content_digest(connection: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(
            "SELECT bundled_content_digest FROM installed_plugins WHERE id = ?1",
            [id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map(Option::flatten)
}

/// 写内容摘要。
pub fn set_bundled_content_digest(
    connection: &Connection,
    id: &str,
    digest: &str,
) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE installed_plugins SET bundled_content_digest = ?1 WHERE id = ?2",
        params![digest, id],
    )?;
    Ok(())
}

/// 随包插件里「内部 strategy 包」不是普通插件：不能出现在目录里，也不能被 apply。
///
/// 判据（上游 `inspectBundledStrategyProvenanceV2`）：`od.strategy` 或
/// `manifest.strategyV2` 存在即视为 strategy 包。
pub fn is_internal_bundled_strategy_v2(record: &InstalledPlugin) -> bool {
    if record.source_kind != "bundled" {
        return false;
    }
    let od = record.manifest.get("od");
    od.map(|value| value.get("strategy").is_some() || value.get("strategyV2").is_some())
        .unwrap_or(false)
        || record.manifest.get("strategyV2").is_some()
}

/// workspace 可见性：随包插件恒可见；本轮没有工作区，用户插件也全可见。
fn plugin_visible_from_workspace(record: &InstalledPlugin, scope: Option<&str>) -> bool {
    if scope.is_some() && record.source_kind == "bundled" {
        return true;
    }
    true
}

/// SQLite 一行 → 记录（`manifest_json` / `capabilities_granted` 反序列化）。
fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstalledPlugin> {
    let manifest_json: String = row.get("manifest_json")?;
    let capabilities_json: String = row.get("capabilities_granted")?;
    let manifest: Value = serde_json::from_str(&manifest_json).unwrap_or_else(|_| json!({}));
    let capabilities_granted: Vec<String> =
        serde_json::from_str(&capabilities_json).unwrap_or_default();
    Ok(InstalledPlugin {
        id: row.get("id")?,
        title: row.get("title")?,
        version: row.get("version")?,
        source_kind: row.get("source_kind")?,
        source: row.get("source")?,
        pinned_ref: row.get("pinned_ref")?,
        source_digest: row.get("source_digest")?,
        source_marketplace_id: row.get("source_marketplace_id")?,
        source_marketplace_entry_name: row.get("source_marketplace_entry_name")?,
        source_marketplace_entry_version: row.get("source_marketplace_entry_version")?,
        marketplace_trust: row.get("marketplace_trust")?,
        resolved_source: row.get("resolved_source")?,
        resolved_ref: row.get("resolved_ref")?,
        manifest_digest: row.get("manifest_digest")?,
        archive_integrity: row.get("archive_integrity")?,
        trust: row.get("trust")?,
        capabilities_granted,
        manifest,
        fs_path: row.get("fs_path")?,
        installed_at: row.get("installed_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// 相对路径 → 绝对路径（用于把 `fsPath` 写进库时也稳定）。
pub fn absolute(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// 供内部复用：解析结果的错误文本拼成一行人话。
pub fn describe_errors(result: &ParseResult) -> String {
    match result {
        Ok(_) => String::new(),
        Err(errors) => errors.join("; "),
    }
}
