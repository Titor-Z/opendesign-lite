//! 本地配置文件支撑的接口：MCP 服务器清单与「有什么新东西」。
//!
//! 移植范围：
//! * `apps/daemon/src/mcp-config.ts` 的 `readMcpConfig` + `sanitizeMcpConfig` /
//!   `sanitizeMcpServer`（配置脏数据一律丢弃，绝不让它进内存）；
//! * `apps/daemon/src/routes/whats-new.ts` 的响应形状。
//!
//! 两处与上游的差异，都写明理由：
//! 1. `/api/mcp/servers` 上游还返回 `templates`（内置模板清单）。我们的模板是
//!    产品内容，没有搬运来源，因此**只返回 `servers`**——返回一个空 `templates`
//!    会让「添加服务器」界面显示"没有可用模板"，那是误导。
//! 2. `/api/whats-new` 上游按发布通道读内容文件。本地版没有内容源，
//!    返回空内容 + `id: null`：这表示"没有更新说明"，而不是"有一条空说明"。

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

/// MCP 传输方式。
const VALID_TRANSPORTS: [&str; 2] = ["stdio", "http"];

/// 服务器 id 允许的字符集（与上游一致：小写字母、数字、点、连字符、下划线）。
fn server_id_is_valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

fn is_plain_object(value: &Value) -> bool {
    value.is_object()
}

fn trimmed_string(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| text.to_string())
}

fn string_array(value: Option<&Value>) -> Option<Vec<String>> {
    let items = value?.as_array()?;
    let collected: Vec<String> = items
        .iter()
        .filter_map(|item| item.as_str())
        .map(|text| text.to_string())
        .collect();
    (!collected.is_empty()).then_some(collected)
}

fn string_map(value: Option<&Value>) -> Option<serde_json::Map<String, Value>> {
    let object = value?.as_object()?;
    let filtered: serde_json::Map<String, Value> = object
        .iter()
        .filter(|(_, value)| value.is_string())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    (!filtered.is_empty()).then_some(filtered)
}

/// 上游 `sanitizeMcpServer`：字段不全或非法一律返回 `None`。
pub fn sanitize_server(raw: &Value) -> Option<Value> {
    if !is_plain_object(raw) {
        return None;
    }
    let id = trimmed_string(raw.get("id"))?;
    if !server_id_is_valid(&id) {
        return None;
    }
    let transport = raw
        .get("transport")
        .and_then(Value::as_str)
        .unwrap_or("stdio")
        .to_string();
    if !VALID_TRANSPORTS.contains(&transport.as_str()) {
        return None;
    }

    let mut server = serde_json::Map::new();
    server.insert("id".to_string(), json!(id));
    server.insert("transport".to_string(), json!(transport));
    // 默认启用：只有显式 false 才是禁用。
    server.insert(
        "enabled".to_string(),
        json!(raw.get("enabled") != Some(&Value::Bool(false))),
    );
    if let Some(label) = trimmed_string(raw.get("label")) {
        server.insert("label".to_string(), json!(label));
    }
    if let Some(template) = trimmed_string(raw.get("templateId")) {
        server.insert("templateId".to_string(), json!(template));
    }

    if transport == "stdio" {
        let command = trimmed_string(raw.get("command"))?;
        server.insert("command".to_string(), json!(command));
        if let Some(args) = string_array(raw.get("args")) {
            server.insert("args".to_string(), json!(args));
        }
        if let Some(env) = string_map(raw.get("env")) {
            server.insert("env".to_string(), Value::Object(env));
        }
    } else {
        let url = trimmed_string(raw.get("url"))?;
        // 只接受 http(s)：防止配置里混进 file:// 或 javascript:。
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return None;
        }
        server.insert("url".to_string(), json!(url));
    }

    Some(Value::Object(server))
}

/// 上游 `sanitizeMcpConfig`：非对象 → 空清单；逐个净化并按 id 去重。
pub fn sanitize_config(raw: &Value) -> Value {
    if !is_plain_object(raw) {
        return json!({ "servers": [] });
    }
    let list = raw
        .get("servers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut servers = Vec::new();
    for entry in list {
        let Some(server) = sanitize_server(&entry) else {
            continue;
        };
        let id = server["id"].as_str().unwrap_or_default().to_string();
        if !seen.insert(id) {
            continue;
        }
        servers.push(server);
    }
    json!({ "servers": servers })
}

/// 读 `mcp-config.json`：文件不存在或 JSON 损坏都返回空清单（上游同此）。
pub fn read_mcp_config(data_dir: &Path) -> Value {
    let path = data_dir.join("mcp-config.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return json!({ "servers": [] });
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
        // 上游此处会打日志后返回空清单；损坏的配置不能把服务带崩。
        return json!({ "servers": [] });
    };
    sanitize_config(&parsed)
}

/// `/api/whats-new` 的响应体。
pub fn whats_new_body(version: &str) -> Value {
    json!({
        "version": version,
        // 本地版没有发布说明内容源：id 与 content 都为空是**如实**表达
        // 「没有更新说明」，而不是一条空说明。
        "id": Value::Null,
        "content": "",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_stdio_server_is_kept() {
        let raw = json!({
            "id": "yucanvas",
            "transport": "stdio",
            "command": "node",
            "args": ["server.mjs"],
        });
        let server = sanitize_server(&raw).expect("应当保留");
        assert_eq!(server["id"], "yucanvas");
        assert_eq!(server["enabled"], true, "默认启用");
        assert_eq!(server["args"][0], "server.mjs");
    }

    #[test]
    fn invalid_servers_are_dropped() {
        for raw in [
            json!({}),
            json!({ "id": "Bad Id", "command": "x" }),
            json!({ "id": "ok", "transport": "carrier-pigeon" }),
            json!({ "id": "ok", "transport": "stdio" }),
            json!({ "id": "ok", "transport": "http", "url": "file:///etc/passwd" }),
        ] {
            assert!(sanitize_server(&raw).is_none(), "应当丢弃：{raw}");
        }
    }

    #[test]
    fn config_dedupes_by_id_and_tolerates_garbage() {
        let raw = json!({
            "servers": [
                { "id": "a", "command": "x" },
                { "id": "a", "command": "y" },
                { "id": "b", "transport": "http", "url": "https://example.com/mcp" },
            ]
        });
        let config = sanitize_config(&raw);
        let servers = config["servers"].as_array().expect("数组");
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["command"], "x", "重复 id 保留第一条");
        assert!(
            sanitize_config(&json!("nope"))["servers"]
                .as_array()
                .expect("数组")
                .is_empty()
        );
    }

    #[test]
    fn missing_or_corrupt_config_yields_empty_list() {
        let dir = std::env::temp_dir().join("od-mcp-missing");
        std::fs::create_dir_all(&dir).expect("目录");
        let _ = std::fs::remove_file(dir.join("mcp-config.json"));
        assert_eq!(
            read_mcp_config(&dir)["servers"]
                .as_array()
                .expect("数组")
                .len(),
            0
        );

        let dir2 = std::env::temp_dir().join("od-mcp-corrupt");
        std::fs::create_dir_all(&dir2).expect("目录");
        std::fs::write(dir2.join("mcp-config.json"), "{not json").expect("写");
        assert_eq!(
            read_mcp_config(&dir2)["servers"]
                .as_array()
                .expect("数组")
                .len(),
            0
        );
    }

    #[test]
    fn whats_new_reports_no_content_instead_of_fake_content() {
        let body = whats_new_body("0.1.0");
        assert_eq!(body["version"], "0.1.0");
        assert!(body["id"].is_null());
        assert_eq!(body["content"], "");
    }
}
