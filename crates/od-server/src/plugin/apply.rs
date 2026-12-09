//! 应用一个已装插件（对齐 `apps/daemon/src/plugins/apply.ts` 的可落地部分）。
//!
//! 返回的是一份**快照式**计算结果（不写库）：谁把它绑定到项目/会话，由运行链决定。
//! 与上游一致的硬契约：
//!
//! 1. 必填输入缺失 → 抛出 `MissingInputs`，路由回 **422** `{error:'missing_inputs',fields:[...]}`。
//! 2. `manifestSourceDigest` = sha256(manifest + 生效输入 + 上下文引用)。
//! 3. `pipeline` 优先用 `od.pipeline`；没有则按 `od.taskKind` 回退到随包 scenario。
//! 4. `capabilitiesGranted` 以**库里已存的**授权为准（重算会撤销用户的收权）。

use rusqlite::Connection;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::record::InstalledPlugin;

/// 缺必填输入。
#[derive(Debug, Clone)]
pub struct MissingInputs {
    pub fields: Vec<String>,
}

/// 应用结果（字段名与上游 `ApplyResult` 一致）。
#[derive(Debug, Clone)]
pub struct ApplyResult {
    pub query: String,
    pub context_items: Value,
    pub inputs: Value,
    pub assets: Value,
    pub mcp_servers: Value,
    pub pipeline: Option<Value>,
    pub genui_surfaces: Value,
    pub project_metadata: Value,
    pub trust: String,
    pub capabilities_granted: Vec<String>,
    pub capabilities_required: Vec<String>,
    pub applied_plugin: Value,
    pub warnings: Vec<String>,
    pub manifest_source_digest: String,
}

impl ApplyResult {
    /// 组装成上游响应体。
    pub fn to_json(&self) -> Value {
        json!({
            "ok": true,
            "query": self.query,
            "contextItems": self.context_items,
            "inputs": self.inputs,
            "assets": self.assets,
            "mcpServers": self.mcp_servers,
            "pipeline": self.pipeline,
            "genuiSurfaces": self.genui_surfaces,
            "projectMetadata": self.project_metadata,
            "trust": self.trust,
            "capabilitiesGranted": self.capabilities_granted,
            "capabilitiesRequired": self.capabilities_required,
            "appliedPlugin": self.applied_plugin,
            "warnings": self.warnings,
            "manifestSourceDigest": self.manifest_source_digest,
        })
    }
}

/// 应用一个插件记录。
pub fn apply_plugin(
    connection: &Connection,
    record: &InstalledPlugin,
    inputs: &Value,
    locale: Option<&str>,
) -> Result<ApplyResult, MissingInputs> {
    let manifest = &record.manifest;
    let od = manifest.get("od").unwrap_or(&Value::Null);
    let declared_inputs = od.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();

    let (coerced, missing) = validate_inputs(&declared_inputs, inputs);
    if !missing.is_empty() {
        return Err(MissingInputs { fields: missing });
    }

    let trust = if record.trust == "restricted" { "restricted" } else { "trusted" };
    let assets = build_asset_refs(od);
    let mcp_servers = od
        .get("context")
        .and_then(|context| context.get("mcp"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let required = super::trust::required_capabilities(manifest);
    // 已存授权是权威：这里只补 `prompt:inject`，不重算。
    let mut granted: Vec<String> = record.capabilities_granted.clone();
    if !granted.contains(&"prompt:inject".to_string()) {
        granted.push("prompt:inject".to_string());
    }
    let task_kind = od
        .get("taskKind")
        .and_then(Value::as_str)
        .unwrap_or("new-generation")
        .to_string();
    let pipeline = resolve_pipeline(connection, manifest, &task_kind);
    let genui_surfaces = od
        .get("genui")
        .and_then(|genui| genui.get("surfaces"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let plugin_title = localized(manifest.get("title_i18n"), locale)
        .or_else(|| manifest.get("title").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| record.title.clone());
    let plugin_description = localized(manifest.get("description_i18n"), locale)
        .or_else(|| manifest.get("description").and_then(Value::as_str).map(str::to_string));

    let query = localized(od.get("useCase").and_then(|use_case| use_case.get("query")), locale)
        .unwrap_or_default();

    let mut project_metadata = Map::new();
    project_metadata.insert("name".to_string(), json!(plugin_title));
    project_metadata.insert("taskKind".to_string(), json!(task_kind));
    if let Some(skill_id) = pick_first_skill_id(od) {
        project_metadata.insert("skillId".to_string(), json!(skill_id));
    }
    if let Some(design_system) = od
        .get("context")
        .and_then(|context| context.get("designSystem"))
        .and_then(|design_system| design_system.get("ref"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        project_metadata.insert("designSystemId".to_string(), json!(design_system));
    }
    let craft_requires = od
        .get("context")
        .and_then(|context| context.get("craft"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !craft_requires.is_empty() {
        project_metadata.insert("craftRequires".to_string(), json!(craft_requires));
    }

    let context_items = context_items(od);
    let digest = manifest_source_digest(manifest, &coerced, &context_items);
    let applied_at = super::record::now_ms();

    let mut snapshot = Map::new();
    snapshot.insert("snapshotId".to_string(), json!(""));
    snapshot.insert("pluginId".to_string(), json!(record.id));
    snapshot.insert("pluginSpecVersion".to_string(), clone_or_null(manifest.get("specVersion").cloned()));
    snapshot.insert("pluginVersion".to_string(), json!(record.version));
    snapshot.insert("manifestSourceDigest".to_string(), json!(digest));
    snapshot.insert(
        "sourceMarketplaceId".to_string(),
        clone_or_null(record.source_marketplace_id.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "sourceMarketplaceEntryName".to_string(),
        clone_or_null(record.source_marketplace_entry_name.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "sourceMarketplaceEntryVersion".to_string(),
        clone_or_null(record.source_marketplace_entry_version.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "marketplaceTrust".to_string(),
        clone_or_null(record.marketplace_trust.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "resolvedSource".to_string(),
        clone_or_null(record.resolved_source.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "resolvedRef".to_string(),
        clone_or_null(record.resolved_ref.as_ref().map(|value| json!(value))),
    );
    snapshot.insert(
        "pinnedRef".to_string(),
        clone_or_null(record.pinned_ref.as_ref().map(|value| json!(value))),
    );
    snapshot.insert("taskKind".to_string(), json!(task_kind));
    snapshot.insert("inputs".to_string(), Value::Object(coerced));
    snapshot.insert("resolvedContext".to_string(), context_items.clone());
    snapshot.insert("craftRequires".to_string(), json!(craft_requires));
    snapshot.insert("capabilitiesGranted".to_string(), json!(granted));
    snapshot.insert("capabilitiesRequired".to_string(), json!(required));
    snapshot.insert("assetsStaged".to_string(), assets.clone());
    snapshot.insert("taskKindAlias".to_string(), Value::Null);
    snapshot.insert("connectorsRequired".to_string(), json!([]));
    snapshot.insert("connectorsResolved".to_string(), json!([]));
    snapshot.insert("mcpServers".to_string(), json!(mcp_servers));
    snapshot.insert("pipeline".to_string(), pipeline.clone().unwrap_or(Value::Null));
    snapshot.insert("genuiSurfaces".to_string(), json!(genui_surfaces));
    snapshot.insert("pluginTitle".to_string(), json!(plugin_title));
    if let Some(description) = &plugin_description {
        snapshot.insert("pluginDescription".to_string(), json!(description));
    }
    if !query.is_empty() {
        snapshot.insert("query".to_string(), json!(query));
    }
    snapshot.insert("status".to_string(), json!("fresh"));
    snapshot.insert("appliedAt".to_string(), json!(applied_at));
    snapshot.remove("taskKindAlias");

    Ok(ApplyResult {
        query,
        context_items,
        inputs: json!(declared_inputs),
        assets,
        mcp_servers: json!(mcp_servers),
        pipeline,
        genui_surfaces: json!(genui_surfaces),
        project_metadata: Value::Object(project_metadata),
        trust: trust.to_string(),
        capabilities_granted: granted,
        capabilities_required: required,
        applied_plugin: Value::Object(snapshot),
        warnings: Vec::new(),
        manifest_source_digest: digest,
    })
}

/// 输入校验：必填缺失 / 默认值填充 / 其余键透传。
fn validate_inputs(
    declared: &[Value],
    raw: &Value,
) -> (Map<String, Value>, Vec<String>) {
    let mut coerced: Map<String, Value> = Map::new();
    let mut missing: Vec<String> = Vec::new();
    let provided = raw.as_object().cloned().unwrap_or_default();

    for field in declared {
        let Some(name) = field.get("name").and_then(Value::as_str) else {
            continue;
        };
        let value = provided.get(name);
        let is_empty = value
            .map(|value| value.is_null() || value.as_str() == Some(""))
            .unwrap_or(true);
        if is_empty {
            let fallback = field.get("default").filter(|value| {
                !value.is_null() && value.as_str() != Some("")
            });
            match fallback {
                Some(fallback) => {
                    coerced.insert(name.to_string(), coerce_scalar(fallback));
                }
                None => {
                    if field.get("required").and_then(Value::as_bool) == Some(true) {
                        missing.push(name.to_string());
                    }
                }
            }
            continue;
        }
        coerced.insert(name.to_string(), coerce_scalar(value.unwrap()));
    }
    // 透传插件作者自定义的额外输入。
    for (key, value) in provided {
        if coerced.contains_key(&key) || value.is_null() {
            continue;
        }
        coerced.insert(key, coerce_scalar(&value));
    }
    (coerced, missing)
}

/// 标量归一：数组拼成 `a, b`，对象转 JSON 文本（与上游 `coerceScalar` 一致）。
fn coerce_scalar(value: &Value) -> Value {
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) => value.clone(),
        Value::Array(items) => json!(items
            .iter()
            .map(|item| match item {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(", ")),
        other => json!(other.to_string()),
    }
}

/// `od.context.assets` → 资产引用列表。
fn build_asset_refs(od: &Value) -> Value {
    let items: Vec<Value> = od
        .get("context")
        .and_then(|context| context.get("assets"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|path| !path.is_empty())
        .map(|path| json!({ "path": path, "src": path, "stageAt": "run-start" }))
        .collect();
    Value::Array(items)
}

/// 上下文条目（技能 / 设计系统 / 资产 / craft），digest 与 `contextItems` 共用。
fn context_items(od: &Value) -> Value {
    let mut items: Vec<Value> = Vec::new();
    if let Some(context) = od.get("context") {
        for key in ["skills", "claudePlugins"] {
            for entry in context.get(key).and_then(Value::as_array).into_iter().flatten() {
                let reference = entry
                    .get("ref")
                    .and_then(Value::as_str)
                    .or_else(|| entry.get("path").and_then(Value::as_str));
                if let Some(reference) = reference {
                    items.push(json!({ "kind": key, "ref": reference }));
                }
            }
        }
        if let Some(design_system) = context
            .get("designSystem")
            .and_then(|value| value.get("ref"))
            .and_then(Value::as_str)
        {
            items.push(json!({ "kind": "designSystem", "ref": design_system }));
        }
        for asset in context.get("assets").and_then(Value::as_array).into_iter().flatten() {
            if let Some(path) = asset.as_str() {
                items.push(json!({ "kind": "asset", "ref": path }));
            }
        }
        for craft in context.get("craft").and_then(Value::as_array).into_iter().flatten() {
            if let Some(name) = craft.as_str() {
                items.push(json!({ "kind": "craft", "ref": name }));
            }
        }
    }
    json!({ "items": items })
}

/// 上下文/输入/清单三者一起算摘要（同一插件同一输入 → 同一摘要）。
fn manifest_source_digest(manifest: &Value, inputs: &Map<String, Value>, context: &Value) -> String {
    let payload = json!({
        "manifest": manifest,
        "inputs": Value::Object(inputs.clone()),
        "resolvedContext": context,
    });
    let text = serde_json::to_string(&payload).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// pipeline：`od.pipeline` 优先，否则按 `od.taskKind` 找随包 scenario。
fn resolve_pipeline(connection: &Connection, manifest: &Value, task_kind: &str) -> Option<Value> {
    let od = manifest.get("od")?;
    if let Some(pipeline) = od.get("pipeline").filter(|value| value.is_object()) {
        return Some(pipeline.clone());
    }
    let scenarios = super::record::list_installed_plugins(connection, None).ok()?;
    scenarios
        .into_iter()
        .filter(|record| {
            record
                .manifest
                .get("od")
                .and_then(|od| od.get("kind"))
                .and_then(Value::as_str)
                == Some("scenario")
                && record
                    .manifest
                    .get("od")
                    .and_then(|od| od.get("taskKind"))
                    .and_then(Value::as_str)
                    == Some(task_kind)
        })
        .find_map(|record| {
            record
                .manifest
                .get("od")
                .and_then(|od| od.get("pipeline"))
                .filter(|value| value.is_object())
                .cloned()
        })
}

/// `od.context.skills[]` 里的第一个**全局**技能 id（插件内相对路径不算）。
fn pick_first_skill_id(od: &Value) -> Option<String> {
    for entry in od
        .get("context")
        .and_then(|context| context.get("skills"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(reference) = entry.get("ref").and_then(Value::as_str) {
            let trimmed = reference.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        let path = entry.get("path").and_then(Value::as_str).unwrap_or("").trim();
        if path.is_empty() {
            continue;
        }
        // `./x`、`../x`、含 `/` 的都是插件内文件，不能当全局技能 id。
        if path.starts_with("./") || path.starts_with("../") || path.contains('/') {
            continue;
        }
        return Some(path.to_string());
    }
    None
}

/// 本地化文本：字符串直接用；对象按 `locale` → 语言前缀 → `en` → 首个非空值。
fn localized(value: Option<&Value>, locale: Option<&str>) -> Option<String> {
    match value? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Object(map) => {
            let candidates: Vec<String> = locale
                .map(|value| vec![value.to_string(), value.split('-').next().unwrap_or(value).to_string()])
                .unwrap_or_default()
                .into_iter()
                .chain(["en".to_string(), "en-US".to_string()])
                .collect();
            for candidate in candidates {
                if let Some(text) = map.get(&candidate).and_then(Value::as_str)
                    && !text.is_empty()
                {
                    return Some(text.to_string());
                }
            }
            map.values()
                .filter_map(Value::as_str)
                .find(|text| !text.is_empty())
                .map(str::to_string)
        }
        _ => None,
    }
}

/// `Option<Value>` → `Value`（缺省即 `null`，保持键存在）。
fn clone_or_null(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::schema::ensure_schema;
    use serde_json::json;

    fn record(manifest: Value) -> InstalledPlugin {
        InstalledPlugin {
            id: "demo".to_string(),
            title: "Demo".to_string(),
            version: "1.0.0".to_string(),
            source_kind: "bundled".to_string(),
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
            trust: "bundled".to_string(),
            capabilities_granted: vec!["prompt:inject".to_string()],
            manifest,
            fs_path: "x".to_string(),
            installed_at: 1,
            updated_at: 1,
        }
    }

    /// 必填输入缺失 → MissingInputs；给了就用给定值。
    #[test]
    fn requires_declared_inputs() {
        let connection = Connection::open_in_memory().unwrap();
        ensure_schema(&connection).unwrap();
        let plugin = record(json!({
            "name": "demo",
            "version": "1.0.0",
            "od": { "inputs": [{ "name": "topic", "required": true }] }
        }));
        let error = apply_plugin(&connection, &plugin, &json!({}), None).unwrap_err();
        assert_eq!(error.fields, vec!["topic".to_string()]);
        let result = apply_plugin(&connection, &plugin, &json!({ "topic": "咖啡" }), None).unwrap();
        assert_eq!(result.applied_plugin["inputs"]["topic"], json!("咖啡"));
    }

    /// 同一插件同一输入 → 摘要稳定；改输入 → 摘要变化。
    #[test]
    fn digest_is_stable_per_inputs() {
        let connection = Connection::open_in_memory().unwrap();
        ensure_schema(&connection).unwrap();
        let plugin = record(json!({ "name": "demo", "version": "1.0.0", "od": { "kind": "skill" } }));
        let first = apply_plugin(&connection, &plugin, &json!({ "a": 1 }), None).unwrap();
        let second = apply_plugin(&connection, &plugin, &json!({ "a": 1 }), None).unwrap();
        assert_eq!(first.manifest_source_digest, second.manifest_source_digest);
        let third = apply_plugin(&connection, &plugin, &json!({ "a": 2 }), None).unwrap();
        assert_ne!(first.manifest_source_digest, third.manifest_source_digest);
    }
}
