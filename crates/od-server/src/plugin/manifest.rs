//! manifest 解析与规范化（对齐 `packages/plugin-runtime/src/{parsers/manifest,
//! adapters/agent-skill,merge}.ts` 与 `packages/contracts/src/plugins/manifest.ts`）。
//!
//! **为什么要「键序规范化」**：上游用 zod 解析，`z.object()` 会按**schema 定义顺序**
//! 重建对象，未知键（passthrough）追加在末尾。因此 `installed_plugins.manifest_json`
//! 里的键序与 `open-design.json` 原文**不同**（例如原文以 `$schema` 开头，落库后以
//! `specVersion` 开头）。要做到「与上游逐字节一致」，我们必须复刻这套顺序，
//! 而不是原样保留 JSON 文本顺序。

use std::collections::HashSet;

use serde_json::{Map, Value, json};

/// 上游 `OPEN_DESIGN_PLUGIN_SPEC_VERSION`。
pub const SPEC_VERSION: &str = "1.0.0";

/// 键序树：`Scalar` 表示「不重排，原样保留」。
#[derive(Clone, Copy)]
pub enum Node {
    Scalar,
    Obj(&'static [Field]),
    Arr(&'static Node),
}

/// 键序树的一个字段。
#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub node: Node,
}

static SCALAR: Node = Node::Scalar;

static REF_PATH: Node = Node::Obj(&[Field {
    key: "path",
    node: SCALAR,
}]);

static REFERENCE: Node = Node::Obj(&[
    Field {
        key: "ref",
        node: SCALAR,
    },
    Field {
        key: "path",
        node: SCALAR,
    },
]);

static MCP_SERVER: Node = Node::Obj(&[
    Field {
        key: "name",
        node: SCALAR,
    },
    Field {
        key: "command",
        node: SCALAR,
    },
    Field {
        key: "args",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "env",
        node: SCALAR,
    },
    Field {
        key: "url",
        node: SCALAR,
    },
]);

static INPUT_FIELD: Node = Node::Obj(&[
    Field {
        key: "name",
        node: SCALAR,
    },
    Field {
        key: "label",
        node: SCALAR,
    },
    Field {
        key: "label_i18n",
        node: SCALAR,
    },
    Field {
        key: "type",
        node: SCALAR,
    },
    Field {
        key: "required",
        node: SCALAR,
    },
    Field {
        key: "options",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "placeholder",
        node: SCALAR,
    },
    Field {
        key: "default",
        node: SCALAR,
    },
]);

static PIPELINE_STAGE: Node = Node::Obj(&[
    Field {
        key: "id",
        node: SCALAR,
    },
    Field {
        key: "atoms",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "repeat",
        node: SCALAR,
    },
    Field {
        key: "until",
        node: SCALAR,
    },
    Field {
        key: "onFailure",
        node: SCALAR,
    },
]);

static PIPELINE: Node = Node::Obj(&[Field {
    key: "stages",
    node: Node::Arr(&PIPELINE_STAGE),
}]);

static GENUI_TRIGGER: Node = Node::Obj(&[
    Field {
        key: "stageId",
        node: SCALAR,
    },
    Field {
        key: "atom",
        node: SCALAR,
    },
]);

static GENUI_OAUTH: Node = Node::Obj(&[
    Field {
        key: "route",
        node: SCALAR,
    },
    Field {
        key: "connectorId",
        node: SCALAR,
    },
    Field {
        key: "mcpServerId",
        node: SCALAR,
    },
]);

static GENUI_COMPONENT: Node = Node::Obj(&[
    Field {
        key: "path",
        node: SCALAR,
    },
    Field {
        key: "export",
        node: SCALAR,
    },
    Field {
        key: "sandbox",
        node: SCALAR,
    },
]);

static GENUI_SURFACE: Node = Node::Obj(&[
    Field {
        key: "id",
        node: SCALAR,
    },
    Field {
        key: "kind",
        node: SCALAR,
    },
    Field {
        key: "persist",
        node: SCALAR,
    },
    Field {
        key: "trigger",
        node: GENUI_TRIGGER,
    },
    Field {
        key: "schema",
        node: SCALAR,
    },
    Field {
        key: "prompt",
        node: SCALAR,
    },
    Field {
        key: "capabilitiesRequired",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "timeout",
        node: SCALAR,
    },
    Field {
        key: "onTimeout",
        node: SCALAR,
    },
    Field {
        key: "default",
        node: SCALAR,
    },
    Field {
        key: "oauth",
        node: GENUI_OAUTH,
    },
    Field {
        key: "component",
        node: GENUI_COMPONENT,
    },
]);

static CONNECTOR_REF: Node = Node::Obj(&[
    Field {
        key: "id",
        node: SCALAR,
    },
    Field {
        key: "tools",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "required",
        node: SCALAR,
    },
]);

static OD_CONTEXT: Node = Node::Obj(&[
    Field {
        key: "skills",
        node: Node::Arr(&REFERENCE),
    },
    Field {
        key: "designSystem",
        node: REFERENCE,
    },
    Field {
        key: "craft",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "assets",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "claudePlugins",
        node: Node::Arr(&REFERENCE),
    },
    Field {
        key: "mcp",
        node: Node::Arr(&MCP_SERVER),
    },
    Field {
        key: "atoms",
        node: Node::Arr(&SCALAR),
    },
]);

static OD_PREVIEW: Node = Node::Obj(&[
    Field {
        key: "type",
        node: SCALAR,
    },
    Field {
        key: "entry",
        node: SCALAR,
    },
    Field {
        key: "poster",
        node: SCALAR,
    },
    Field {
        key: "video",
        node: SCALAR,
    },
    Field {
        key: "gif",
        node: SCALAR,
    },
    Field {
        key: "motion",
        node: SCALAR,
    },
]);

static OD_EXAMPLE_OUTPUT: Node = Node::Obj(&[
    Field {
        key: "path",
        node: SCALAR,
    },
    Field {
        key: "title",
        node: SCALAR,
    },
]);

static OD_USE_CASE: Node = Node::Obj(&[
    Field {
        key: "query",
        node: SCALAR,
    },
    Field {
        key: "exampleOutputs",
        node: Node::Arr(&OD_EXAMPLE_OUTPUT),
    },
]);

static OD_ENGINE: Node = Node::Obj(&[Field {
    key: "od",
    node: SCALAR,
}]);

static OD_CONNECTORS: Node = Node::Obj(&[
    Field {
        key: "required",
        node: Node::Arr(&CONNECTOR_REF),
    },
    Field {
        key: "optional",
        node: Node::Arr(&CONNECTOR_REF),
    },
]);

static OD_GENUI: Node = Node::Obj(&[Field {
    key: "surfaces",
    node: Node::Arr(&GENUI_SURFACE),
}]);

static OD: Node = Node::Obj(&[
    Field {
        key: "kind",
        node: SCALAR,
    },
    Field {
        key: "taskKind",
        node: SCALAR,
    },
    Field {
        key: "mode",
        node: SCALAR,
    },
    Field {
        key: "platform",
        node: SCALAR,
    },
    Field {
        key: "scenario",
        node: SCALAR,
    },
    Field {
        key: "engineRequirements",
        node: OD_ENGINE,
    },
    Field {
        key: "preview",
        node: OD_PREVIEW,
    },
    Field {
        key: "useCase",
        node: OD_USE_CASE,
    },
    Field {
        key: "context",
        node: OD_CONTEXT,
    },
    Field {
        key: "pipeline",
        node: PIPELINE,
    },
    Field {
        key: "genui",
        node: OD_GENUI,
    },
    Field {
        key: "connectors",
        node: OD_CONNECTORS,
    },
    Field {
        key: "inputs",
        node: Node::Arr(&INPUT_FIELD),
    },
    Field {
        key: "capabilities",
        node: Node::Arr(&SCALAR),
    },
]);

static MANIFEST_AUTHOR: Node = Node::Obj(&[
    Field {
        key: "name",
        node: SCALAR,
    },
    Field {
        key: "url",
        node: SCALAR,
    },
]);

static MANIFEST_COMPAT: Node = Node::Obj(&[
    Field {
        key: "agentSkills",
        node: Node::Arr(&REF_PATH),
    },
    Field {
        key: "claudePlugins",
        node: Node::Arr(&REF_PATH),
    },
]);

/// 根顺序 = 上游 `{ specVersion: CONST, ...zodOutput }`：`specVersion` 永远第一，
/// 其余按 `PluginManifestSchema` 定义顺序，未知键追加在末尾。
static MANIFEST_ROOT: Node = Node::Obj(&[
    Field {
        key: "specVersion",
        node: SCALAR,
    },
    Field {
        key: "$schema",
        node: SCALAR,
    },
    Field {
        key: "name",
        node: SCALAR,
    },
    Field {
        key: "title",
        node: SCALAR,
    },
    Field {
        key: "title_i18n",
        node: SCALAR,
    },
    Field {
        key: "version",
        node: SCALAR,
    },
    Field {
        key: "description",
        node: SCALAR,
    },
    Field {
        key: "description_i18n",
        node: SCALAR,
    },
    Field {
        key: "author",
        node: MANIFEST_AUTHOR,
    },
    Field {
        key: "license",
        node: SCALAR,
    },
    Field {
        key: "homepage",
        node: SCALAR,
    },
    Field {
        key: "publishedAt",
        node: SCALAR,
    },
    Field {
        key: "icon",
        node: SCALAR,
    },
    Field {
        key: "tags",
        node: Node::Arr(&SCALAR),
    },
    Field {
        key: "compat",
        node: MANIFEST_COMPAT,
    },
    Field {
        key: "od",
        node: OD,
    },
]);

/// 解析结果：成功给出规范化后的 manifest，失败给出逐条错误（`路径: 说明`）。
pub type ParseResult = Result<Value, Vec<String>>;

/// 只校验不重排（合并之后再跑；上游 `validateSafe` 也在合并后）。
///
/// 重排必须发生在**合并之前**：上游先对 sidecar 做 zod 解析，再把 adapter 深合并进去，
/// 因此 adapter 补的键会追加在尾部（如 `od.context.designSystem` 出现在 `assets` 之后）。
pub fn validate_manifest(value: &Value) -> Result<(), Vec<String>> {
    let Some(object) = value.as_object() else {
        return Err(vec!["<root>: expected object".to_string()]);
    };
    let mut errors: Vec<String> = Vec::new();
    let name = object.get("name").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() {
        errors.push("name: Required".to_string());
    } else if !is_safe_manifest_name(name) {
        errors.push("name: Invalid".to_string());
    }
    if object.get("version").and_then(Value::as_str).unwrap_or("").is_empty() {
        errors.push("version: Required".to_string());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// 解析 `open-design.json` 文本。
pub fn parse_manifest(raw: &str) -> ParseResult {
    match serde_json::from_str::<Value>(raw) {
        Ok(value) => parse_manifest_object(value),
        Err(error) => Err(vec![format!(
            "open-design.json is not valid JSON: {error}"
        )]),
    }
}

/// 解析一个已经读成 `Value` 的 manifest 对象。
///
/// 校验只做上游 schema 里**会影响落库内容**的部分：`name` 必填且符合
/// `^[a-z0-9][a-z0-9._-]*$`、`version` 非空、`specVersion` 非空字符串。
/// 其余字段全部 passthrough——上游同样是 permissive。
pub fn parse_manifest_object(value: Value) -> ParseResult {
    let Value::Object(mut object) = value else {
        return Err(vec!["<root>: expected object".to_string()]);
    };
    let mut errors: Vec<String> = Vec::new();

    let name = object.get("name").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() {
        errors.push("name: Required".to_string());
    } else if !is_safe_manifest_name(name) {
        errors.push("name: Invalid".to_string());
    }
    let version = object.get("version").and_then(Value::as_str).unwrap_or("");
    if version.is_empty() {
        errors.push("version: Required".to_string());
    }
    if let Some(spec) = object.get("specVersion")
        && !spec.is_string()
    {
        errors.push("specVersion: Expected string".to_string());
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    // `specVersion` 缺省时补常量（上游 `{ specVersion: CONST, ...data }`）。
    if !object.contains_key("specVersion") {
        object.insert("specVersion".to_string(), json!(SPEC_VERSION));
    }
    let canonical = canonicalize(Value::Object(object), &MANIFEST_ROOT);
    Ok(apply_schema_defaults(canonical))
}

/// 上游 schema 里唯一会「补默认值」的地方：`connectors.*[].tools` 默认 `[]`。
fn apply_schema_defaults(value: Value) -> Value {
    let mut root = value;
    let Some(od) = root.get_mut("od").and_then(Value::as_object_mut) else {
        return root;
    };
    let Some(connectors) = od.get_mut("connectors").and_then(Value::as_object_mut) else {
        return root;
    };
    for key in ["required", "optional"] {
        let Some(Value::Array(items)) = connectors.get_mut(key) else {
            continue;
        };
        for item in items.iter_mut() {
            if let Value::Object(entry) = item
                && !entry.contains_key("tools")
            {
                entry.insert("tools".to_string(), json!([]));
            }
        }
    }
    root
}

/// `name` 的合法字符集（上游 `^[a-z0-9][a-z0-9._-]*$`）。
pub fn is_safe_manifest_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    chars.all(|ch| {
        ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-')
    })
}

/// 按键序树重排：已知键按 schema 顺序，未知键按原顺序追加。
fn canonicalize(value: Value, node: &Node) -> Value {
    match node {
        Node::Scalar => value,
        Node::Arr(item) => match value {
            Value::Array(items) => Value::Array(items.into_iter().map(|one| canonicalize(one, item)).collect()),
            other => other,
        },
        Node::Obj(fields) => {
            let Value::Object(source) = value else {
                return value;
            };
            let mut ordered = Map::new();
            let mut known: HashSet<&str> = HashSet::new();
            for field in fields.iter() {
                known.insert(field.key);
                if let Some(child) = source.get(field.key) {
                    ordered.insert(field.key.to_string(), canonicalize(child.clone(), &field.node));
                }
            }
            for (key, child) in source {
                if known.contains(key.as_str()) {
                    continue;
                }
                ordered.insert(key, child);
            }
            Value::Object(ordered)
        }
    }
}

/// 合并实现（对齐 `merge.ts`）：`open-design.json` 优先，adapter 只补空缺；
/// `compat.agentSkills` / `compat.claudePlugins` 按 `path` 做并集。
pub fn merge_manifests(sidecar: Option<Value>, adapters: Vec<Value>) -> Value {
    let mut layers: Vec<Value> = Vec::new();
    if let Some(sidecar) = sidecar {
        layers.push(sidecar);
    }
    layers.extend(adapters);

    let mut root = layers.first().cloned().unwrap_or_else(|| json!({}));
    for layer in layers.iter().skip(1) {
        deep_merge(&mut root, layer);
    }
    if let Some(compat) = merge_compat(&layers) {
        if let Value::Object(object) = &mut root {
            object.insert("compat".to_string(), compat);
        }
    }
    root
}

/// 只填空缺的深合并；`compat` 单独处理（并集）。
fn deep_merge(target: &mut Value, source: &Value) {
    let (Value::Object(target), Value::Object(source)) = (target, source) else {
        return;
    };
    for (key, value) in source {
        if key == "compat" || value.is_null() {
            continue;
        }
        match (target.get_mut(key), value) {
            (Some(existing), Value::Object(_)) if existing.is_object() => {
                deep_merge(existing, value);
            }
            (Some(_), _) => {}
            (None, _) => {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

/// `compat` 并集：先 sidecar 后 adapter，按 `path` 去重。
fn merge_compat(layers: &[Value]) -> Option<Value> {
    let mut skills: Vec<Value> = Vec::new();
    let mut plugins: Vec<Value> = Vec::new();
    let mut seen_skills: HashSet<String> = HashSet::new();
    let mut seen_plugins: HashSet<String> = HashSet::new();
    for layer in layers {
        let Some(compat) = layer.get("compat").and_then(Value::as_object) else {
            continue;
        };
        for (key, bucket, seen) in [
            ("agentSkills", &mut skills, &mut seen_skills),
            ("claudePlugins", &mut plugins, &mut seen_plugins),
        ] {
            let Some(Value::Array(refs)) = compat.get(key) else {
                continue;
            };
            for entry in refs {
                let Some(path) = entry.get("path").and_then(Value::as_str) else {
                    continue;
                };
                if !seen.insert(path.to_string()) {
                    continue;
                }
                bucket.push(entry.clone());
            }
        }
    }
    if skills.is_empty() && plugins.is_empty() {
        return None;
    }
    let mut compat = Map::new();
    if !skills.is_empty() {
        compat.insert("agentSkills".to_string(), Value::Array(skills));
    }
    if !plugins.is_empty() {
        compat.insert("claudePlugins".to_string(), Value::Array(plugins));
    }
    Some(Value::Object(compat))
}

/// SKILL.md → manifest（对齐 `adapters/agent-skill.ts`）。
///
/// 随包插件都带 `open-design.json`，所以这里的主要作用是把
/// `compat.agentSkills = [{ path: "./SKILL.md" }]` 补进并集，以及给只有
/// `SKILL.md` 的用户插件提供最小 manifest。
pub fn adapt_agent_skill(raw: &str, folder_id: &str) -> (Value, Vec<String>) {
    let (frontmatter, body) = crate::skills::parse_frontmatter(raw);
    let mut warnings: Vec<String> = Vec::new();
    let od = frontmatter
        .get("od")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));

    let name = frontmatter
        .get("name")
        .and_then(Value::as_str)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| folder_id.to_string());
    let title = localized_pair(&frontmatter, "en_name", "zh_name");
    let title_text = frontmatter
        .get("en_name")
        .and_then(Value::as_str)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| humanize_name(&name));
    let description_i18n = localized_pair(&frontmatter, "en_description", "zh_description");
    let description = frontmatter
        .get("en_description")
        .and_then(Value::as_str)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            frontmatter
                .get("description")
                .and_then(Value::as_str)
                .map(|value| value.to_string())
        })
        .unwrap_or_default();
    let version = frontmatter
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .to_string();
    let tags = string_array(frontmatter.get("tags"));

    let design_system = od.get("design_system").filter(|value| value.is_object()).map(|entry| {
        let mut object = Map::new();
        if let Some(reference) = entry.get("ref").and_then(Value::as_str).filter(|v| !v.is_empty()) {
            object.insert("ref".to_string(), json!(reference));
        }
        if let Some(primary) = entry.get("primary").and_then(Value::as_bool) {
            object.insert("primary".to_string(), json!(primary));
        }
        Value::Object(object)
    });
    let craft = od
        .get("craft")
        .and_then(|value| value.get("requires"))
        .and_then(Value::as_array)
        .map(|items| {
            Value::Array(
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|text| json!(text)))
                    .collect(),
            )
        });
    let inputs = map_inputs(od.get("inputs"), &mut warnings);
    if od.get("parameters").map(Value::is_array).unwrap_or(false) {
        warnings.push(
            "SKILL.md od.parameters is preserved as adapter metadata; v1 manifest does not expose live sliders"
                .to_string(),
        );
    }
    let preview = od.get("preview").filter(|value| value.is_object()).map(|entry| {
        let mut object = Map::new();
        for key in ["type", "entry"] {
            if let Some(text) = entry.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()) {
                object.insert(key.to_string(), json!(text));
            }
        }
        Value::Object(object)
    });

    let mut od_out = Map::new();
    od_out.insert("kind".to_string(), json!("skill"));
    od_out.insert(
        "taskKind".to_string(),
        od.get("taskKind")
            .and_then(Value::as_str)
            .map(|value| json!(value))
            .unwrap_or_else(|| json!("new-generation")),
    );
    for key in ["mode", "platform", "scenario"] {
        if let Some(text) = od.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()) {
            od_out.insert(key.to_string(), json!(text));
        }
    }
    if let Some(preview) = preview {
        od_out.insert("preview".to_string(), preview);
    }
    od_out.insert(
        "useCase".to_string(),
        json!({ "query": example_prompt(&frontmatter, &od, &body) }),
    );
    let mut context = Map::new();
    if let Some(design_system) = design_system {
        context.insert("designSystem".to_string(), design_system);
    }
    if let Some(craft) = craft {
        context.insert("craft".to_string(), craft);
    }
    // 上游总是写 `context: { designSystem?, craft? }`；两个都缺时落库是空对象 `{}`，
    // 不是省略键。
    od_out.insert("context".to_string(), Value::Object(context));
    if let Some(inputs) = inputs {
        od_out.insert("inputs".to_string(), inputs);
    }

    let mut manifest = Map::new();
    manifest.insert("specVersion".to_string(), json!(SPEC_VERSION));
    manifest.insert("name".to_string(), json!(name));
    manifest.insert("title".to_string(), json!(title_text));
    if let Some(title) = title {
        manifest.insert("title_i18n".to_string(), title);
    }
    manifest.insert("version".to_string(), json!(version));
    if !description.is_empty() {
        manifest.insert("description".to_string(), json!(description));
    }
    if let Some(description) = description_i18n {
        manifest.insert("description_i18n".to_string(), description);
    }
    if let Some(tags) = tags {
        manifest.insert("tags".to_string(), tags);
    }
    manifest.insert(
        "compat".to_string(),
        json!({ "agentSkills": [{ "path": "./SKILL.md" }] }),
    );
    manifest.insert("od".to_string(), Value::Object(od_out));

    (Value::Object(manifest), warnings)
}

/// `en_*` / `zh_*` 两个 frontmatter 字段合成 `{en, zh-CN}`。
fn localized_pair(frontmatter: &Value, en_key: &str, zh_key: &str) -> Option<Value> {
    let mut out = Map::new();
    if let Some(text) = frontmatter.get(en_key).and_then(Value::as_str) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            out.insert("en".to_string(), json!(trimmed));
        }
    }
    if let Some(text) = frontmatter.get(zh_key).and_then(Value::as_str) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            out.insert("zh-CN".to_string(), json!(trimmed));
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(Value::Object(out))
    }
}

/// 非空字符串数组；全空返回 `None`（上游不写空数组）。
fn string_array(value: Option<&Value>) -> Option<Value> {
    let items = value?.as_array()?;
    let collected: Vec<Value> = items
        .iter()
        .filter_map(|item| item.as_str())
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .map(|text| json!(text))
        .collect();
    if collected.is_empty() {
        None
    } else {
        Some(Value::Array(collected))
    }
}

/// `od.inputs` → manifest `inputs`（类型词表映射见上游 `mapInputs`）。
fn map_inputs(value: Option<&Value>, warnings: &mut Vec<String>) -> Option<Value> {
    let mut out: Vec<Value> = Vec::new();
    for raw in value?.as_array()? {
        let Some(entry) = raw.as_object() else {
            continue;
        };
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let raw_type = entry
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("string")
            .to_string();
        let mapped = match raw_type.as_str() {
            "integer" => "number",
            "enum" => "select",
            "upload" => "file",
            "string" | "text" | "select" | "number" | "boolean" | "file" => raw_type.as_str(),
            other => {
                warnings.push(format!(
                    "SKILL.md inputs[{name}].type='{other}' is not in the v1 input vocabulary; falling back to 'string'"
                ));
                "string"
            }
        };
        let options = entry
            .get("options")
            .or_else(|| entry.get("values"))
            .and_then(Value::as_array)
            .map(|items| {
                Value::Array(
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(|text| json!(text)))
                        .collect(),
                )
            })
            .filter(|value| value.as_array().map(|items| !items.is_empty()).unwrap_or(false));
        let mut field = Map::new();
        field.insert("name".to_string(), json!(name));
        if let Some(label) = entry.get("label").and_then(Value::as_str).filter(|v| !v.is_empty()) {
            field.insert("label".to_string(), json!(label));
        }
        field.insert("type".to_string(), json!(mapped));
        if let Some(required) = entry.get("required").and_then(Value::as_bool) {
            field.insert("required".to_string(), json!(required));
        }
        if let Some(options) = options {
            field.insert("options".to_string(), options);
        }
        if let Some(placeholder) = entry
            .get("placeholder")
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            field.insert("placeholder".to_string(), json!(placeholder));
        }
        if let Some(default) = entry.get("default") {
            field.insert("default".to_string(), default.clone());
        }
        out.push(Value::Object(field));
    }
    if out.is_empty() {
        None
    } else {
        Some(Value::Array(out))
    }
}

/// 示例查询：`od.example_prompt` → `description` 首行 → 正文一级标题。
fn example_prompt(frontmatter: &Value, od: &Value, body: &str) -> String {
    if let Some(text) = od.get("example_prompt").and_then(Value::as_str) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(text) = frontmatter.get("description").and_then(Value::as_str) {
        if let Some(line) = text.split(['\r', '\n']).map(|line| line.trim()).find(|line| !line.is_empty()) {
            return line.to_string();
        }
    }
    body.lines()
        .map(|line| line.trim())
        .find_map(|line| line.strip_prefix("# ").map(|rest| rest.trim().to_string()))
        .unwrap_or_default()
}

/// `blog-post` → `Blog Post`。
fn humanize_name(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 键序必须与 zod 输出一致：`specVersion` 在前，未知键追加末尾。
    #[test]
    fn canonicalizes_like_zod() {
        let source = json!({
            "$schema": "s",
            "name": "demo",
            "version": "1.0.0",
            "od": { "surface": "x", "kind": "skill" },
            "zzz": 1
        });
        let manifest = parse_manifest_object(source).expect("解析");
        let keys: Vec<&String> = manifest.as_object().unwrap().keys().collect();
        assert_eq!(
            keys.iter().map(|key| key.as_str()).collect::<Vec<_>>(),
            vec!["specVersion", "$schema", "name", "version", "od", "zzz"]
        );
        let od_keys: Vec<&String> = manifest["od"].as_object().unwrap().keys().collect();
        assert_eq!(od_keys.iter().map(|k| k.as_str()).collect::<Vec<_>>(), vec!["kind", "surface"]);
        assert_eq!(manifest["specVersion"], json!("1.0.0"));
    }

    /// 非法 name / 缺 version 直接失败，错误口径是 `路径: 说明`。
    #[test]
    fn rejects_unsafe_name_and_missing_version() {
        let errors = parse_manifest_object(json!({ "name": "Bad Name", "version": "1" })).unwrap_err();
        assert!(errors.iter().any(|error| error.starts_with("name: ")));
        let errors = parse_manifest_object(json!({ "name": "ok" })).unwrap_err();
        assert!(errors.iter().any(|error| error.starts_with("version: ")));
    }

    /// 合并：sidecar 优先，adapter 补空缺，compat 并集按 path 去重。
    #[test]
    fn merges_sidecar_over_adapter() {
        let sidecar = json!({
            "name": "demo",
            "version": "1.0.0",
            "title": "Sidecar",
            "od": { "mode": "m" },
            "compat": { "agentSkills": [{ "path": "./a.md" }] }
        });
        let adapter = json!({
            "name": "demo",
            "version": "0.0.0",
            "title": "Adapter",
            "od": { "mode": "other", "kind": "skill" },
            "compat": { "agentSkills": [{ "path": "./a.md" }, { "path": "./SKILL.md" }] }
        });
        let merged = merge_manifests(Some(sidecar), vec![adapter]);
        assert_eq!(merged["title"], json!("Sidecar"));
        assert_eq!(merged["od"]["mode"], json!("m"));
        assert_eq!(merged["od"]["kind"], json!("skill"));
        let compat = merged["compat"]["agentSkills"].as_array().unwrap();
        assert_eq!(compat.len(), 2);
        assert_eq!(compat[1]["path"], json!("./SKILL.md"));
    }

    /// SKILL.md 适配：compat 指向 `./SKILL.md`，`od.kind` 固定 skill。
    #[test]
    fn adapts_skill_markdown() {
        let raw = "---\nname: demo-skill\nen_name: Demo\ndescription: first line\ntags: [a, b]\n---\n# Heading\n";
        let (manifest, warnings) = adapt_agent_skill(raw, "demo-skill");
        assert!(warnings.is_empty());
        assert_eq!(manifest["name"], json!("demo-skill"));
        assert_eq!(manifest["title"], json!("Demo"));
        assert_eq!(manifest["od"]["kind"], json!("skill"));
        assert_eq!(manifest["od"]["useCase"]["query"], json!("first line"));
        assert_eq!(manifest["compat"]["agentSkills"][0]["path"], json!("./SKILL.md"));
    }
}
