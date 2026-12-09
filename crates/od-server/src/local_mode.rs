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

/// `GET /api/analytics/config`（形状：`packages/contracts/src/analytics/public-params.ts`
/// 的 `AnalyticsConfigResponse` = `{enabled, env, key, host, installationId?}`）。
///
/// 本地版不接任何分析服务：`enabled:false` 且 key/host 为 null 就是事实。
/// 若回 501，前端两处（异常追踪与埋点初始化）会各自重试。
pub fn analytics_config() -> Value {
    json!({
        "enabled": false,
        "env": "local",
        "key": Value::Null,
        "host": Value::Null,
        "installationId": Value::Null,
    })
}

/// `POST /api/active`（上游只记「前台项目」的活跃时间，响应体不被前端读取）。
///
/// 单机版没有多实例/在线状态，收下即完成；回 501 反而会被重试。
pub fn active_ack() -> Value {
    json!({ "ok": true })
}

/// `GET /api/integrations/vela/status`（前端 `message-center-client.ts` 读 `loggedIn`）。
///
/// 本构建没有云端账号体系，永未登录——这是事实，不是故障。
pub fn vela_status() -> Value {
    json!({ "loggedIn": false })
}

/// `GET /api/plugins`（上游 `routes/plugins/index.ts`：`res.json({ plugins })`）。
///
/// 插件运行时属明确不做的域（SURFACE 一），所以目录为空。
pub fn plugins() -> Value {
    json!({ "plugins": [] })
}

/// `GET /api/media/config`（前端读 `providers` 对象）。
/// 单机版没有配置任何媒体供应商。
pub fn media_config() -> Value {
    json!({ "providers": {} })
}

/// `GET /api/connectors/composio/config`（前端读 `configured` / `apiKeyTail`）。
pub fn composio_config() -> Value {
    json!({ "configured": false, "apiKeyTail": "" })
}

/// `GET /api/live-artifacts`（录制形状：`{artifacts: [...]}`）。
/// 项目里没有实时看板产物时，空数组就是真实答案。
pub fn live_artifacts() -> Value {
    json!({ "artifacts": [] })
}

/// `GET /api/projects/:id/conversations/:cid/comments`（前端读 `comments` 数组）。
/// 本地评论功能未实现，没有评论就是空数组。
pub fn preview_comments() -> Value {
    json!({ "comments": [] })
}

/// `GET /api/projects/:id/collab/status`（`collab-client.ts` 逐字段做类型守卫）。
///
/// 单机项目没有协作绑定：未发布、无同步状态、无其他成员。
/// 因为客户端对每个字段都用 `typeof` 兜底，给出这些显式 null 是最诚实的形状。
pub fn project_collab_status() -> Value {
    json!({
        "publishedVersion": Value::Null,
        "materializedVersion": Value::Null,
        "syncState": Value::Null,
        "ownerMemberId": Value::Null,
        "ownerDisplayName": Value::Null,
        "ownerRole": Value::Null,
        "awaitingFirstMaterialization": false,
        "contentTransferState": Value::Null,
    })
}

/// `GET /api/memory`（前端读 `entries` 数组）。记忆库属不做的域（SURFACE 一）。
pub fn memory_entries() -> Value {
    json!({ "entries": [] })
}

/// `GET /api/memory/extractions`（前端读 `extractions` 数组）。
pub fn memory_extractions() -> Value {
    json!({ "extractions": [] })
}

/// `GET /api/github/open-design`（更新检查；前端读 `available` 之类的字段）。
/// 本地版无发布渠道，永远没有新版本。
pub fn update_check() -> Value {
    json!({ "available": false, "latest": Value::Null, "url": Value::Null })
}

/// `GET /api/connectors/discovery`（录制：`{connectors:[...]}`，含 tool 清单）。
///
/// 上游列的是云端 Composio 目录；本构建没有账号也不联网，所以目录为空。
/// 形状保持 `connectors` 数组 + `meta`（前端只读 `connectors`）。
pub fn connector_discovery() -> Value {
    json!({ "connectors": [], "meta": { "refreshedAt": Value::Null } })
}

/// `GET /api/integrations/vela/message-center-public/messages`
/// （录制：`{messages:[],nextCursor:null,unreadCount:0}`）。
///
/// 这个形状与上游**完全一致**：无账号时上游也回空列表。
pub fn message_center_public() -> Value {
    json!({ "messages": [], "nextCursor": Value::Null, "unreadCount": 0 })
}

/// `GET /api/media/providers/aihubmix/models`（前端读 `models` 数组）。
///
/// 上游是**远程拉取**公开目录，本地版不联网：`models: []` 会让前端
/// 回退到内置的种子模型（`mergeAihubmixModels`），下拉不会变空，
/// 也不会每开一次设置就刷一条 501。
pub fn aihubmix_models() -> Value {
    json!({ "models": [] })
}

/// `GET /api/agents`：**只报我们支持的 agent**（pi / opencode）。
///
/// od-patch: LM-006 上游列 27 个 CLI，本构建只报两个（见 docs/LocalModifications.md）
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
    // 用平台环境层解析的 PATH：GUI 启动时环境变量 PATH 可能只有系统目录。
    let path = od_env::effective_path();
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

    /// 分析配置必须带 `enabled:false`：前端以它为「关闭」的唯一依据。
    #[test]
    fn analytics_config_is_disabled_with_null_credentials() {
        let body = analytics_config();
        assert_eq!(body["enabled"], false);
        assert!(body["key"].is_null());
        assert!(body["host"].is_null());
    }

    #[test]
    fn vela_status_is_logged_out() {
        assert_eq!(vela_status()["loggedIn"], false);
    }

    #[test]
    fn empty_catalogues_are_arrays_not_objects() {
        assert!(plugins()["plugins"].is_array());
        assert!(live_artifacts()["artifacts"].is_array());
        assert!(preview_comments()["comments"].is_array());
        assert!(memory_entries()["entries"].is_array());
        assert!(memory_extractions()["extractions"].is_array());
        assert!(media_config()["providers"].is_object());
    }

    /// 协作状态：客户端逐字段 `typeof` 守卫，但 `awaitingFirstMaterialization`
    /// 必须是布尔（不是 null），否则会被 `=== true` 判成 undefined。
    #[test]
    fn collab_status_uses_explicit_nulls_and_boolean() {
        let body = project_collab_status();
        assert_eq!(body["awaitingFirstMaterialization"], false);
        assert!(body["publishedVersion"].is_null());
        assert!(body["contentTransferState"].is_null());
    }

    /// 公告栏：形状必须与录制一致（无账号时上游也回空列表）。
    #[test]
    fn message_center_matches_recorded_shape() {
        let body = message_center_public();
        assert!(body["messages"].is_array());
        assert!(body["nextCursor"].is_null());
        assert_eq!(body["unreadCount"], 0);
    }

    /// 其他三个空事实：字段名与类型要对，不能编。
    #[test]
    fn remaining_empty_facts_have_right_types() {
        assert!(connector_discovery()["connectors"].is_array());
        assert!(connector_discovery()["meta"].is_object());
        assert!(aihubmix_models()["models"].is_array());
    }
}
