//! 插件市场（对齐 `apps/daemon/src/plugins/{marketplaces,marketplace-seed}.ts` 与
//! `routes/plugins/marketplaces.ts`）。
//!
//! 两个来源：
//!
//! 1. **种子市场**：仓库里 vendored 的 `plugins/registry/<id>/open-design-marketplace.json`，
//!    启动时写进 `plugin_marketplaces`。官方市场的 manifest 会把 478 个随包插件条目
//!    合并进 `plugins` 数组（`metadata.bundledPreinstallCount` 同时改写）。
//! 2. **用户市场**：`POST /api/marketplaces` 新增，`/:id/refresh` 重新拉取。
//!
//! 注意 `GET /api/marketplaces/:id` 只读表；官方市场若没被种子写过就是 404（上游同行为）。

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};

use super::record::InstalledPlugin;
use super::{COMMUNITY_MARKETPLACE_FILE, OFFICIAL_MARKETPLACE_FILE, OFFICIAL_MARKETPLACE_ID, REGISTRY_DIR};

/// 上游默认市场仓库与路径（URL 推导用）。
const DEFAULT_MARKETPLACE_REPO: &str = "nexu-io/open-design";
const DEFAULT_MARKETPLACE_REPO_REF: &str = "main";
const DEFAULT_MARKETPLACE_REGISTRY_PATH: &str = "plugins/registry";

/// 一个市场（响应形状与上游 `MarketplaceRow` 一致）。
#[derive(Debug, Clone)]
pub struct Marketplace {
    pub id: String,
    pub url: String,
    pub spec_version: String,
    pub version: String,
    pub trust: String,
    pub manifest: Value,
    pub added_at: i64,
    pub refreshed_at: i64,
}

impl Marketplace {
    /// 序列化：键序与上游一致（`addedAt` / `refreshedAt` 在末尾）。
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "url": self.url,
            "specVersion": self.spec_version,
            "version": self.version,
            "trust": self.trust,
            "manifest": self.manifest,
            "addedAt": self.added_at,
            "refreshedAt": self.refreshed_at,
        })
    }
}

/// 市场仓库根 URL（可用 `OD_MARKETPLACE_REGISTRY_BASE_URL` 覆盖）。
pub fn registry_base_url() -> String {
    if let Ok(explicit) = std::env::var("OD_MARKETPLACE_REGISTRY_BASE_URL") {
        let trimmed = explicit.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let repo = std::env::var("OD_MARKETPLACE_REPO")
        .ok()
        .map(|value| value.trim().trim_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MARKETPLACE_REPO.to_string());
    let git_ref = std::env::var("OD_MARKETPLACE_REPO_REF")
        .ok()
        .map(|value| value.trim().trim_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MARKETPLACE_REPO_REF.to_string());
    let registry_path = std::env::var("OD_MARKETPLACE_REGISTRY_PATH")
        .ok()
        .map(|value| value.trim().trim_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MARKETPLACE_REGISTRY_PATH.to_string());
    format!("https://raw.githubusercontent.com/{repo}/{git_ref}/{registry_path}")
}

/// 某个种子市场 id 对应的 manifest URL。
pub fn manifest_url_for_registry(id: &str) -> String {
    format!(
        "{}/{}/open-design-marketplace.json",
        registry_base_url(),
        id.trim().trim_matches('/')
    )
}

/// 从 URL 反推种子 id（只认自家仓库 / 已配置基址）。
pub fn registry_id_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = registry_base_url();
    if let Some(id) = id_from_base(trimmed, &base) {
        return Some(id);
    }
    for public in [
        "https://open-design.ai/marketplace",
        "https://open-design.ai/plugins",
    ] {
        if trimmed == format!("{public}/open-design-marketplace.json") {
            return Some(OFFICIAL_MARKETPLACE_ID.to_string());
        }
        if let Some(id) = id_from_base(trimmed, public) {
            return Some(id);
        }
    }
    let path = trimmed
        .strip_prefix("https://raw.githubusercontent.com/")?
        .split('/')
        .collect::<Vec<_>>();
    if path.len() < 6 {
        return None;
    }
    let marker = path
        .iter()
        .position(|part| *part == "plugins" && path.get(1).is_some())
        .into_iter()
        .find(|index| path.get(index + 1) == Some(&"registry"))?;
    let id = path.get(marker + 2)?;
    if path.get(marker + 3) != Some(&"open-design-marketplace.json") {
        return None;
    }
    Some((*id).to_string())
}

/// `<base>/<id>/open-design-marketplace.json` → id。
fn id_from_base(url: &str, base_url: &str) -> Option<String> {
    let base = base_url.trim_end_matches('/');
    let stripped = url.strip_prefix(&format!("{base}/"))?;
    let id = stripped.strip_suffix("/open-design-marketplace.json")?;
    if id.is_empty() || id.contains('/') {
        return None;
    }
    Some(id.to_string())
}

/// 列表：按 `added_at` 升序（种子社区在前、官方在后）。
pub fn list(connection: &Connection) -> rusqlite::Result<Vec<Marketplace>> {
    let mut statement = connection.prepare(
        "SELECT id, url, spec_version, version, trust, manifest_json, added_at, refreshed_at
         FROM plugin_marketplaces ORDER BY added_at ASC",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(
            |(id, url, spec_version, version, trust, manifest_json, added_at, refreshed_at)| {
                let manifest: Value =
                    serde_json::from_str(&manifest_json).unwrap_or_else(|_| json!({}));
                Marketplace {
                    spec_version: if spec_version.is_empty() {
                        manifest
                            .get("specVersion")
                            .and_then(Value::as_str)
                            .unwrap_or("1.0.0")
                            .to_string()
                    } else {
                        spec_version
                    },
                    version: if version == "0.0.0" {
                        manifest
                            .get("version")
                            .and_then(Value::as_str)
                            .unwrap_or("0.0.0")
                            .to_string()
                    } else {
                        version
                    },
                    trust: normalize_trust(&trust),
                    id,
                    url,
                    manifest,
                    added_at,
                    refreshed_at,
                }
            },
        )
        .collect())
}

/// 单个市场（只读表）。
pub fn get(connection: &Connection, id: &str) -> rusqlite::Result<Option<Marketplace>> {
    Ok(list(connection)?
        .into_iter()
        .find(|marketplace| marketplace.id == id))
}

/// 改信任档（返回更新后的行，不存在返回 `None`）。
pub fn set_trust(
    connection: &Connection,
    id: &str,
    trust: &str,
) -> rusqlite::Result<Option<Marketplace>> {
    let affected = connection.execute(
        "UPDATE plugin_marketplaces SET trust = ?1 WHERE id = ?2",
        params![normalize_trust(trust), id],
    )?;
    if affected == 0 {
        return Ok(None);
    }
    get(connection, id)
}

/// 删市场；不存在返回 `false`。
pub fn remove(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    let affected = connection.execute("DELETE FROM plugin_marketplaces WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

/// 写入/更新一个市场（种子与刷新共用）。
pub fn upsert(
    connection: &Connection,
    id: &str,
    url: &str,
    trust: &str,
    manifest_text: &str,
) -> rusqlite::Result<Marketplace> {
    let manifest: Value = serde_json::from_str(manifest_text).unwrap_or_else(|_| json!({}));
    let spec_version = manifest
        .get("specVersion")
        .and_then(Value::as_str)
        .unwrap_or("1.0.0")
        .to_string();
    let version = manifest
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .to_string();
    let now = super::record::now_ms();
    let existing = get(connection, id)?;
    let added_at = existing.as_ref().map(|row| row.added_at).unwrap_or(now);
    let trust = normalize_trust(trust);
    connection.execute(
        "INSERT INTO plugin_marketplaces (id, url, spec_version, version, trust, manifest_json, added_at, refreshed_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(id) DO UPDATE SET
           url = excluded.url,
           spec_version = excluded.spec_version,
           version = excluded.version,
           trust = excluded.trust,
           manifest_json = excluded.manifest_json,
           refreshed_at = excluded.refreshed_at",
        params![id, url, spec_version, version, trust, manifest_text, added_at, now],
    )?;
    Ok(Marketplace {
        id: id.to_string(),
        url: url.to_string(),
        spec_version,
        version,
        trust,
        manifest,
        added_at,
        refreshed_at: now,
    })
}

/// 信任档归一化：未知值按 `restricted`。
fn normalize_trust(value: &str) -> String {
    match value {
        "official" | "trusted" => value.to_string(),
        _ => "restricted".to_string(),
    }
}

/// 市场 manifest 的键序规范化（对齐 `contracts/plugins/marketplace.ts` 的 zod 输出顺序）。
///
/// 上游把种子文本过一遍 `parseMarketplace`，条目会按 schema 顺序重建、未知键追加在末尾，
/// 所以库里存的不是文件原文。
pub fn normalize_manifest(text: &str) -> String {
    let Ok(parsed) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    let Some(object) = parsed.as_object() else {
        return text.to_string();
    };
    let mut manifest = Map::new();
    let top_order = [
        "$schema",
        "specVersion",
        "name",
        "version",
        "owner",
        "metadata",
        "plugins",
    ];
    for key in top_order {
        if let Some(value) = object.get(key) {
            manifest.insert(key.to_string(), value.clone());
        }
    }
    for (key, value) in object {
        if !top_order.contains(&key.as_str()) {
            manifest.insert(key.clone(), value.clone());
        }
    }
    if !manifest.contains_key("specVersion") {
        manifest.insert("specVersion".to_string(), json!("1.0.0"));
    }
    if let Some(Value::Object(owner)) = manifest.get_mut("owner") {
        let mut ordered = Map::new();
        for key in ["name", "url"] {
            if let Some(value) = owner.get(key) {
                ordered.insert(key.to_string(), value.clone());
            }
        }
        for (key, value) in owner.iter() {
            if key != "name" && key != "url" {
                ordered.insert(key.clone(), value.clone());
            }
        }
        *owner = ordered;
    }
    if let Some(Value::Object(metadata)) = manifest.get_mut("metadata") {
        let mut ordered = Map::new();
        for key in ["description", "version"] {
            if let Some(value) = metadata.get(key) {
                ordered.insert(key.to_string(), value.clone());
            }
        }
        for (key, value) in metadata.iter() {
            if key != "description" && key != "version" {
                ordered.insert(key.clone(), value.clone());
            }
        }
        *metadata = ordered;
    }
    if let Some(Value::Array(entries)) = manifest.get_mut("plugins") {
        *entries = entries
            .iter()
            .map(|entry| normalize_entry(entry.clone()))
            .collect();
    }
    serde_json::to_string(&Value::Object(manifest)).unwrap_or_else(|_| text.to_string())
}

/// 单个市场条目的键序（`MarketplacePluginEntrySchema` 定义顺序）。
fn normalize_entry(entry: Value) -> Value {
    let Value::Object(source) = entry else {
        return entry;
    };
    let order = [
        "name",
        "source",
        "version",
        "ref",
        "dist",
        "versions",
        "distTags",
        "integrity",
        "manifestDigest",
        "publisher",
        "homepage",
        "license",
        "capabilitiesSummary",
        "deprecated",
        "yanked",
        "yankedAt",
        "yankReason",
        "tags",
        "title",
        "title_i18n",
        "description",
        "description_i18n",
        "icon",
    ];
    let mut ordered = Map::new();
    for key in order {
        if let Some(value) = source.get(key) {
            ordered.insert(key.to_string(), value.clone());
        }
    }
    for (key, value) in source {
        if !order.contains(&key.as_str()) {
            ordered.insert(key, value);
        }
    }
    Value::Object(ordered)
}

/// 随包插件 → 官方市场条目（`server.ts:3738-3760` 的字段映射）。
pub fn bundled_entries(records: &[InstalledPlugin], bundled_root: &str) -> Vec<Value> {
    records
        .iter()
        .map(|record| {
            let manifest = &record.manifest;
            let relative = record
                .fs_path
                .strip_prefix(bundled_root)
                .map(|rest| rest.trim_start_matches(['\\', '/']).replace('\\', "/"))
                .unwrap_or_default();
            let mut entry = Map::new();
            entry.insert("name".to_string(), json!(format!("{}/{}", super::OFFICIAL_ENTRY_PREFIX, record.id)));
            entry.insert("title".to_string(), json!(record.title));
            if let Some(title_i18n) = manifest.get("title_i18n") {
                entry.insert("title_i18n".to_string(), title_i18n.clone());
            }
            if let Some(description) = manifest.get("description") {
                entry.insert("description".to_string(), description.clone());
            }
            if let Some(description_i18n) = manifest.get("description_i18n") {
                entry.insert("description_i18n".to_string(), description_i18n.clone());
            }
            entry.insert("version".to_string(), json!(record.version));
            entry.insert(
                "source".to_string(),
                json!(format!("github:nexu-io/open-design@main/plugins/_official/{relative}")),
            );
            entry.insert(
                "publisher".to_string(),
                json!({ "id": "open-design", "url": "https://open-design.ai" }),
            );
            if let Some(homepage) = manifest.get("homepage") {
                entry.insert("homepage".to_string(), homepage.clone());
            }
            if let Some(license) = manifest.get("license") {
                entry.insert("license".to_string(), license.clone());
            }
            if let Some(tags) = manifest.get("tags") {
                entry.insert("tags".to_string(), tags.clone());
            }
            if let Some(capabilities) = manifest
                .get("od")
                .and_then(|od| od.get("capabilities"))
                .filter(|value| value.is_array())
            {
                entry.insert("capabilitiesSummary".to_string(), capabilities.clone());
            }
            Value::Object(entry)
        })
        .collect()
}

/// 官方市场 manifest：种子文件 + 随包条目合并（按 `name` 去重，种子优先）。
pub fn merge_official_manifest(manifest_text: &str, entries: &[Value]) -> String {
    let Ok(mut parsed) = serde_json::from_str::<Value>(manifest_text) else {
        return manifest_text.to_string();
    };
    let Some(object) = parsed.as_object_mut() else {
        return manifest_text.to_string();
    };
    let existing = object
        .get("plugins")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut seen: std::collections::HashSet<String> = existing
        .iter()
        .filter_map(|entry| entry.get("name").and_then(Value::as_str))
        .map(|name| name.to_lowercase())
        .collect();
    let mut plugins = existing;
    for entry in entries {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        if name.is_empty() || !seen.insert(name) {
            continue;
        }
        plugins.push(entry.clone());
    }
    let metadata = object
        .entry("metadata".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(metadata) = metadata.as_object_mut() {
        metadata.insert("bundledPreinstallCount".to_string(), json!(entries.len()));
    }
    object.insert("plugins".to_string(), Value::Array(plugins));
    serde_json::to_string(&parsed).unwrap_or_else(|_| manifest_text.to_string())
}

/// 启动时灌入两个种子市场（幂等）。
pub fn seed_marketplaces(
    connection: &Connection,
    registry_root: &std::path::Path,
    entries: &[Value],
) -> rusqlite::Result<Vec<String>> {
    let mut seeded = Vec::new();
    let mut ids: Vec<String> = [
        COMMUNITY_MARKETPLACE_FILE,
        OFFICIAL_MARKETPLACE_FILE,
    ]
    .iter()
    .filter_map(|relative| {
        let path = registry_root.join(relative);
        let id = path.parent()?.file_name()?.to_string_lossy().to_string();
        path.is_file().then_some(id)
    })
    .collect();
    ids.sort();
    for id in ids {
        let path = registry_root.join(&id).join("open-design-marketplace.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let text = if id == OFFICIAL_MARKETPLACE_ID {
            merge_official_manifest(&raw, entries)
        } else {
            raw
        };
        let text = normalize_manifest(&text);
        let trust = if id == OFFICIAL_MARKETPLACE_ID {
            "official"
        } else {
            "restricted"
        };
        upsert(connection, &id, &manifest_url_for_registry(&id), trust, &text)?;
        seeded.push(id);
    }
    Ok(seeded)
}

/// 种子文件是否存在（测试与诊断用）。
pub fn registry_file(id: &str) -> std::path::PathBuf {
    crate::paths::asset(REGISTRY_DIR)
        .join(id)
        .join("open-design-marketplace.json")
}

/// 该市场当前行是否存在（`get` 的布尔版，便于路由判断 404）。
pub fn exists(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    let found: Option<i64> = connection
        .query_row(
            "SELECT 1 FROM plugin_marketplaces WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::schema::ensure_schema;

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("内存库");
        ensure_schema(&connection).expect("建表");
        connection
    }

    /// URL ↔ 种子 id 双向可逆，非自家仓库的外链返回 None。
    #[test]
    fn registry_ids_round_trip() {
        let url = manifest_url_for_registry("official");
        assert_eq!(registry_id_from_url(&url).as_deref(), Some("official"));
        assert_eq!(
            registry_id_from_url("https://open-design.ai/marketplace/open-design-marketplace.json")
                .as_deref(),
            Some("official")
        );
        assert_eq!(registry_id_from_url("https://example.com/x.json"), None);
    }

    /// 种子写入幂等，`addedAt` 保留、`refreshedAt` 前进。
    #[test]
    fn upsert_keeps_added_at() {
        let connection = memory();
        let first = upsert(
            &connection,
            "community",
            "https://example.com/c.json",
            "restricted",
            r#"{"name":"c","version":"1.0.0","specVersion":"1.0.0","plugins":[]}"#,
        )
        .expect("首次");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let second = upsert(
            &connection,
            "community",
            "https://example.com/c.json",
            "restricted",
            r#"{"name":"c","version":"1.1.0","specVersion":"1.0.0","plugins":[]}"#,
        )
        .expect("再次");
        assert_eq!(first.added_at, second.added_at);
        assert_eq!(second.version, "1.1.0");
        assert!(second.refreshed_at >= first.refreshed_at);
        assert_eq!(list(&connection).expect("列表").len(), 1);
    }

    /// 官方 manifest 合并：种子条目优先，随包条目追加，计数被改写。
    #[test]
    fn merges_official_entries() {
        let seed = r#"{"name":"o","version":"0.1.0","specVersion":"1.0.0","metadata":{"x":1},"plugins":[{"name":"open-design/a"}]}"#;
        let entries = vec![json!({"name":"open-design/a"}), json!({"name":"open-design/b"})];
        let merged = merge_official_manifest(seed, &entries);
        let parsed: Value = serde_json::from_str(&merged).expect("合法 JSON");
        assert_eq!(parsed["plugins"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["metadata"]["bundledPreinstallCount"], json!(2));
        assert_eq!(parsed["metadata"]["x"], json!(1));
    }
}
