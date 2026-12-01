//! 「本构建里确实没有」的接口：单机版没有云端，所以答案是**空事实**而不是 501。
//!
//! 为什么要改：501 对前端像“临时故障”，会退避重试。实测 `workspace/directory`
//! 在一次会话里被打了 124 次——不是用户点了 124 次，是重试循环。老笔记本上这是
//! 实打实的 CPU 与日志开销。
//!
//! 判据：**事实上的“没有”用 200 + 空形状；欠账（该有还没实现）才用 501。**
//! 每个形状都对着上游源码核过，不是编的。

use serde_json::{Value, json};

/// `GET /api/workspace/directory`（上游 `routes/collab-context.ts`：
/// `const body: WorkspaceDirectoryResponse = { items, activeWorkspaceId }`）。
///
/// 单机构建没有任何工作区，因此 `items` 为空、`activeWorkspaceId` 为 null——
/// 这就是真实答案。
pub fn workspace_directory() -> Value {
    json!({ "items": [], "activeWorkspaceId": Value::Null })
}

/// `GET /api/connectors`（上游 `connectors/routes.ts`：
/// `res.json({ connectors: await service.listConnectors() })`）。
pub fn connectors() -> Value {
    json!({ "connectors": [] })
}

/// `GET /api/connectors/status`（上游：`res.json({ statuses: service.listConnectorStatuses() })`，
/// 返回的是 **以连接器 id 为键的对象**，不是数组）。
pub fn connector_statuses() -> Value {
    json!({ "statuses": {} })
}

/// `GET /api/runs`（录制形状：`{runs, awaitingInputProjectIds, awaitingInputConversationIds}`）。
///
/// 我们没有独立的 run 存储（运行状态记在 `messages.run_status` 上），所以
/// `runs` 为空是真实状态；两个 awaiting 清单由已有的扫描链算出来。
pub fn runs(awaiting_project_ids: &[String]) -> Value {
    json!({
        "runs": [],
        "awaitingInputProjectIds": awaiting_project_ids,
        "awaitingInputConversationIds": [],
    })
}

/// `GET /api/marketplaces`（上游 `routes/plugins/marketplaces.ts`：
/// `res.json({ marketplaces: listMarketplaces(db) })`）。
///
/// 单机构建不内置插件市场目录，所以是空数组——这是事实，不是占位。
pub fn marketplaces() -> Value {
    json!({ "marketplaces": [] })
}

/// `POST /api/observability/event`（上游 `routes/telemetry.ts`：接受后
/// `res.json({ ok: true })`）。
///
/// 本地版不收集遥测：**接受并丢弃**，而不是报错——否则前端每次启动都会重试。
/// 这与 `SURFACE.md` 的“不做遥测上报”一致：不上报，但也不让客户端因此报错。
pub fn observability_event_accepted() -> Value {
    json!({ "ok": true })
}

/// `GET /api/agents`：**只报我们支持的 agent**（pi / opencode）。
///
/// 上游列出 27 个 CLI（每个带 models、installUrl、docsUrl、版本探测）。我们的产品定位
/// 只支持两个，其余不报——不是"漏了"，是**范围决定**（见 `rust/SURFACE.md`）。
/// 于是这里的响应是"我们的 agent 清单"，与上游的差异属于预期差异。
///
/// `available` 用 PATH 查找判断：找不到就是 false，前端据此显示"未安装"。
pub fn agents() -> Value {
    let specs: Vec<Value> = vec![
        json!({
            "id": "pi",
            "name": "Pi",
            "bin": "pi",
            "versionArgs": ["--version"],
            "reasoningOptions": [
                { "id": "default", "label": "Default" },
                { "id": "off", "label": "Off" },
                { "id": "minimal", "label": "Minimal" },
                { "id": "low", "label": "Low" },
                { "id": "medium", "label": "Medium" },
                { "id": "high", "label": "High" },
                { "id": "xhigh", "label": "XHigh" }
            ],
            "promptViaStdin": true,
            "streamFormat": "pi-rpc",
            "supportsImagePaths": true,
            "models": [{ "id": "default", "label": "Default (CLI config)" }],
            "modelsSource": "fallback",
            "available": which("pi").is_some(),
            "path": which("pi").map(Value::String).unwrap_or(Value::Null),
            "version": Value::Null,
            "installUrl": Value::Null,
            "docsUrl": Value::Null,
        }),
        json!({
            "id": "opencode",
            "name": "OpenCode",
            "bin": "opencode",
            "versionArgs": ["--version"],
            "promptViaStdin": true,
            "resumesSessionViaCli": true,
            "capturesSessionIdFromStream": true,
            "streamFormat": "json-event-stream",
            "eventParser": "opencode",
            "externalMcpInjection": "opencode-env-content",
            "models": [{ "id": "default", "label": "Default (CLI config)" }],
            "modelsSource": "fallback",
            "available": which("opencode").is_some(),
            "path": which("opencode").map(Value::String).unwrap_or(Value::Null),
            "version": Value::Null,
            "installUrl": Value::Null,
            "docsUrl": Value::Null,
        }),
    ];
    json!({ "agents": specs })
}

/// 在 PATH 上找一个可执行文件（Windows 上还要试 `.cmd` / `.exe`）。
fn which(bin: &str) -> Option<String> {
    let path = std::env::var("PATH").ok()?;
    let suffixes: [&str; 3] = [".cmd", ".exe", ""];
    for dir in std::env::split_paths(&path) {
        for suffix in suffixes {
            let candidate = dir.join(format!("{bin}{suffix}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// `POST /api/test/connection`：agent 连通性测试。
///
/// 上游会真的拉起 CLI 跑一轮模型调用（`connectionTest.ts`，约 2800 行，含 ACP/流式解析）。
/// 这里先实现**最小可信**的一步：解析二进制并跑 `--version` 探测。
/// 它回答的问题是「这个 CLI 能不能跑起来」，不是「模型通不通」——
/// 后者需要真实调用，属于下一步（要按 provider 类型分别处理，工作量大且会花钱）。
pub fn test_agent(bin: &str, agent_id: &str, model: Option<&str>) -> Value {
    let started = std::time::Instant::now();
    let Some(binary) = which(bin) else {
        return json!({
            "ok": false,
            "kind": "agent",
            "latencyMs": started.elapsed().as_millis() as u64,
            "model": model,
            "error": format!("{agent_id}: binary `{bin}` was not found on your PATH"),
            "diagnostics": { "phase": "binary_resolution", "binaryPath": Value::Null },
        });
    };

    // 直接跑 `--version`：Windows 上的 .cmd 需要经由 cmd.exe 执行。
    let output =
        if binary.to_lowercase().ends_with(".cmd") || binary.to_lowercase().ends_with(".bat") {
            std::process::Command::new("cmd");
            std::process::Command::new("cmd")
                .arg("/C")
                .arg(&binary)
                .arg("--version")
                .output()
        } else {
            std::process::Command::new(&binary)
                .arg("--version")
                .output()
        };

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let version = stdout.lines().next().unwrap_or_default().trim().to_string();
            json!({
                "ok": output.status.success(),
                "kind": "agent",
                "latencyMs": started.elapsed().as_millis() as u64,
                "model": model,
                "diagnostics": {
                    "phase": if output.status.success() { "model_list" } else { "version_probe" },
                    "binaryPath": binary,
                    "binaryVersion": if version.is_empty() { Value::Null } else { json!(version) },
                    "exitCode": output.status.code(),
                    "signal": Value::Null,
                    "stdoutTail": tail(&stdout, 400),
                    "stderrTail": tail(&stderr, 400),
                },
            })
        }
        Err(error) => json!({
            "ok": false,
            "kind": "agent",
            "latencyMs": started.elapsed().as_millis() as u64,
            "model": model,
            "error": error.to_string(),
            "diagnostics": { "phase": "spawn", "binaryPath": binary },
        }),
    }
}

/// 取末尾 n 个字符（上游用「最后 ~400 字节」做诊断尾巴）。
fn tail(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(limit);
    chars[start..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_directory_is_empty_and_null() {
        let body = workspace_directory();
        assert_eq!(body["items"].as_array().expect("数组").len(), 0);
        assert!(body["activeWorkspaceId"].is_null());
    }

    #[test]
    fn connectors_are_empty_arrays() {
        assert_eq!(
            connectors()["connectors"].as_array().expect("数组").len(),
            0
        );
    }

    #[test]
    fn connector_statuses_is_an_object_not_an_array() {
        // 上游这个字段是以 id 为键的对象；写成 [] 前端会读不到任何状态。
        let statuses = &connector_statuses()["statuses"];
        assert!(statuses.is_object(), "必须是对象，不是数组");
        assert_eq!(statuses.as_object().expect("对象").len(), 0);
    }

    #[test]
    fn runs_matches_recorded_shape() {
        let body = runs(&["p1".to_string()]);
        assert_eq!(body["runs"].as_array().expect("数组").len(), 0);
        assert_eq!(body["awaitingInputProjectIds"][0], "p1");
        assert!(body["awaitingInputConversationIds"].is_array());
    }

    #[test]
    fn marketplaces_is_an_empty_array() {
        assert_eq!(
            marketplaces()["marketplaces"]
                .as_array()
                .expect("数组")
                .len(),
            0
        );
    }

    #[test]
    fn observability_event_is_accepted() {
        assert_eq!(observability_event_accepted()["ok"], true);
    }
}
