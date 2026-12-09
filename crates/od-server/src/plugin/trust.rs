//! 可信层级与 capability 解析（对齐 `apps/daemon/src/plugins/trust.ts`）。
//!
//! 上游只有 `trusted` / `restricted` 两档，但随包插件的 `trust` 列存的是
//! `bundled`（第三种取值，由 `plugins/bundled.ts` 直接写入）。它**按 restricted
//! 处理**：随包插件默认只拿 `prompt:inject`，需要能力时由 apply 阶段显式授予。

use serde_json::Value;

/// 可信插件的默认能力集。
pub const TRUSTED_DEFAULT_CAPABILITIES: [&str; 5] = [
    "prompt:inject",
    "mcp:*",
    "connector:*",
    "genui:*",
    "pipeline:*",
];

/// 受限插件（含随包插件）的默认能力集。
pub const RESTRICTED_DEFAULT_CAPABILITIES: [&str; 1] = ["prompt:inject"];

/// 本地安装默认 `trusted`，其余默认 `restricted`。
pub fn default_trust_for_source_kind(source_kind: &str) -> &'static str {
    if source_kind == "local" {
        "trusted"
    } else {
        "restricted"
    }
}

/// 某档信任的默认能力集（`bundled` 与 `restricted` 同档）。
pub fn default_capabilities(trust: &str) -> Vec<String> {
    if trust == "trusted" {
        TRUSTED_DEFAULT_CAPABILITIES
            .iter()
            .map(|value| value.to_string())
            .collect()
    } else {
        RESTRICTED_DEFAULT_CAPABILITIES
            .iter()
            .map(|value| value.to_string())
            .collect()
    }
}

/// manifest **要求**的能力（apply 阶段的授权依据）。
pub fn required_capabilities(manifest: &Value) -> Vec<String> {
    let mut required: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    required.insert("prompt:inject".to_string());
    let od = manifest.get("od").unwrap_or(&Value::Null);

    for server in array(od, &["context", "mcp"]) {
        if let Some(name) = server.get("name").and_then(Value::as_str) {
            required.insert(format!("mcp:{name}"));
        }
    }
    for connector in array(od, &["connectors", "required"]) {
        if let Some(id) = connector.get("id").and_then(Value::as_str) {
            required.insert(format!("connector:{id}"));
        }
    }
    for connector in array(od, &["connectors", "optional"]) {
        if let Some(id) = connector.get("id").and_then(Value::as_str) {
            required.insert(format!("connector:{id}?"));
        }
    }
    for surface in array(od, &["genui", "surfaces"]) {
        if let Some(kind) = surface.get("kind").and_then(Value::as_str) {
            required.insert(format!("genui:{kind}"));
        }
    }
    let stage_count = od
        .get("pipeline")
        .and_then(|pipeline| pipeline.get("stages"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    if stage_count > 0 {
        required.insert("pipeline:*".to_string());
    }
    for capability in od
        .get("capabilities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(text) = capability.as_str()
            && !text.is_empty()
        {
            required.insert(text.to_string());
        }
    }
    required.into_iter().collect()
}

/// 按信任档位算出应授予的能力集（`trusted` 额外并入 manifest 要求的能力）。
pub fn resolve_capabilities_granted(manifest: &Value, trust: &str) -> Vec<String> {
    let mut granted: std::collections::BTreeSet<String> =
        default_capabilities(trust).into_iter().collect();
    if trust == "trusted" {
        for capability in required_capabilities(manifest) {
            granted.insert(capability.trim_end_matches('?').to_string());
        }
    }
    granted.into_iter().collect()
}

/// 取 `od.context.mcp` 这类嵌套数组；缺一层就返回空。
fn array<'a>(od: &'a Value, path: &[&str]) -> &'a [Value] {
    let mut current = od;
    for key in path {
        match current.get(*key) {
            Some(next) => current = next,
            None => return &[],
        }
    }
    current.as_array().map(Vec::as_slice).unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 随包插件（trust='bundled'）只拿 `prompt:inject`——与上传出物逐条一致。
    #[test]
    fn bundled_gets_only_prompt_inject() {
        let manifest = json!({ "od": { "context": { "mcp": [{ "name": "fs" }] } } });
        assert_eq!(
            resolve_capabilities_granted(&manifest, "bundled"),
            vec!["prompt:inject"]
        );
    }

    /// 可信插件并入 manifest 要求的能力，乐观后缀被剥掉，结果排序去重。
    #[test]
    fn trusted_merges_required_capabilities() {
        let manifest = json!({
            "od": {
                "context": { "mcp": [{ "name": "fs" }] },
                "connectors": { "optional": [{ "id": "github" }] },
                "genui": { "surfaces": [{ "kind": "form" }] },
                "pipeline": { "stages": [{ "id": "plan", "atoms": [] }] }
            }
        });
        let granted = resolve_capabilities_granted(&manifest, "trusted");
        assert!(granted.contains(&"mcp:fs".to_string()));
        assert!(granted.contains(&"connector:github".to_string()));
        assert!(granted.contains(&"genui:form".to_string()));
        assert!(granted.contains(&"pipeline:*".to_string()));
    }
}
