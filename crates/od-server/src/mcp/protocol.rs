//! MCP 的 stdio 传输层：按行读 JSON-RPC 2.0，按行写回。
//!
//! 为什么手写而不引 SDK：我们只需要 6 个方法（`initialize`、
//! `tools/list`、`tools/call`、`resources/list`、`resources/read`、`ping`）、
//! 不需要 notification 的服务器推送、不需要 HTTP 传输。手写约 150 行，
//! 行为完全可控，也便于逐帧比对上游 `mcp.ts` 的回包形状。
//!
//! 协议要点（MCP stdio）：
//! - **一行一条 JSON**，不能带换行；stdout 只放协议消息，日志一律走 stderr；
//! - `initialize` 回 `protocolVersion` + `capabilities` + `serverInfo`；
//! - `notifications/initialized` 等通知**不回应**；
//! - 请求带 `id` 才回应，通知没有 `id`；
//! - 出错回 `{jsonrpc:"2.0", id, error:{code, message}}`。

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use super::exec::{ToolExecutor, error_content};
use super::tools;
use crate::mcp::brief::BriefStore;
use crate::mcp::tools::brief_card_uri;

/// 支持的协议版本：与上游 `@modelcontextprotocol/sdk` 的当前默认值一致。
pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// stdio 服务的会话状态。
pub struct StdioSession {
    executor: ToolExecutor,
    /// brief 草稿仓库：只在进程内存，15 分钟过期。
    briefs: BriefStore,
    /// 客户端在 `initialize` 时报的名字，仅用于日志。
    client_name: String,
    /// 是否已收到 `initialize`（未初始化时拒绝其它请求，与 SDK 行为一致）。
    initialized: bool,
}

impl StdioSession {
    /// 新建会话。`base_url` 是本地守护进程地址。
    pub fn new(base_url: String) -> Self {
        StdioSession {
            executor: ToolExecutor::new(base_url),
            briefs: BriefStore::new(),
            client_name: String::new(),
            initialized: false,
        }
    }

    /// 读 stdin 逐行处理，直到 EOF。
    pub fn run(mut self) -> std::io::Result<()> {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        for line in stdin.lock().lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let response = self.handle_line(trimmed);
            if let Some(payload) = response {
                // 一行一条消息；写完立即 flush，否则客户端会一直等。
                writeln!(stdout, "{payload}")?;
                stdout.flush()?;
            }
        }
        Ok(())
    }

    /// 处理一行输入，返回要写回的行（通知返回 None）。
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let request: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(err) => {
                return Some(serde_json::to_string(&json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("parse error: {err}") }
                }))
                .unwrap_or_default());
            }
        };
        let id = request.get("id").cloned();
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        // 通知（无 id）不回应；我们目前不需要处理任何通知的内容。
        let id = id?;
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
        let outcome = self.dispatch(&method, &params);
        let payload = match outcome {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        };
        Some(serde_json::to_string(&payload).unwrap_or_default())
    }

    /// 方法分派。
    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                self.client_name = params["clientInfo"]["name"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_string();
                self.initialized = true;
                Ok(json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": crate::identity::MCP_SERVER_NAME,
                        "version": crate::identity::PRODUCT_VERSION
                    },
                    "instructions": instructions()
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                self.require_initialized()?;
                Ok(json!({ "tools": tools::defs() }))
            }
            "tools/call" => {
                self.require_initialized()?;
                let name = params["name"].as_str().unwrap_or("");
                let mut args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                if !tools::has(name) {
                    return Ok(error_content(&format!("unknown tool: {name}")));
                }
                // collect_brief 支持从 `_meta` 补 locale（上游 `_localeFromMcpToolMetadata`）。
                if name == "collect_brief" && args.get("locale").is_none() {
                    if let Some(locale) = locale_from_meta(params.get("_meta")) {
                        args["locale"] = json!(locale);
                    }
                }
                // brief 两个工具不走 HTTP：草稿就活在当前进程里。
                match name {
                    "collect_brief" => {
                        self.briefs.sweep();
                        return Ok(match self.briefs.collect(&args) {
                            Ok(result) => result,
                            Err(message) => error_content(&message),
                        });
                    }
                    "confirm_brief" => {
                        return Ok(match self.briefs.confirm(&args) {
                            Ok(result) => result,
                            Err(message) => error_content(&message),
                        });
                    }
                    _ => {}
                }
                match self.executor.call(name, &args) {
                    Ok(result) => Ok(result),
                    Err(err) => Ok(error_content(&err.0)),
                }
            }
            "resources/list" => {
                self.require_initialized()?;
                Ok(self.list_resources())
            }
            "resources/read" => {
                self.require_initialized()?;
                let uri = params["uri"].as_str().unwrap_or("");
                // 卡片是本地生成的静态资源，不需要问守护进程。
                if uri == brief_card_uri() {
                    return Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "text/html",
                            "text": crate::mcp::brief::card_html(),
                        }]
                    }));
                }
                match self.executor.read_resource(uri) {
                    Ok(result) => Ok(result),
                    Err(err) => Err((-32602, err.0)),
                }
            }
            other => Err((-32601, format!("method not found: {other}"))),
        }
    }

    /// 未初始化就调用业务方法时按 SDK 的口径拒绝。
    fn require_initialized(&self) -> Result<(), (i64, String)> {
        if self.initialized {
            return Ok(());
        }
        Err((-32002, "server not initialized".to_string()))
    }

    /// 资源清单：守护进程侧的技能/设计系统/当前上下文 + 本地 brief 卡片。
    fn list_resources(&self) -> Value {
        let mut payload = self.executor.list_resources();
        if let Some(scheme) = payload.get_mut("resources").and_then(Value::as_array_mut) {
            scheme.push(json!({
                "uri": brief_card_uri(),
                "name": "OpenDesign brief card",
                "description": "Interactive brief card rendered by MCP-capable clients.",
                "mimeType": "text/html",
            }));
        }
        payload
    }
}

/// 从 `_meta` 里读语言：兼容几种常见键名，读不到就不传（下游回落 en）。
fn locale_from_meta(meta: Option<&Value>) -> Option<String> {
    let meta = meta?;
    for key in ["locale", "openai/locale", "mcp/locale"] {
        if let Some(value) = meta.get(key).and_then(Value::as_str) {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// `initialize` 回包里的 instructions：告诉连上来的编程助手该怎么用这些工具。
///
/// 相对上游删掉了 OpenDesign Cloud / 账号相关段落——本构建没有账号体系，
/// 写着只会让 agent 去调用不存在的工具（见 `docs/Extensions.md` EXT-005）。
fn instructions() -> String {
    let scheme = crate::identity::RESOURCE_SCHEME;
    [
        "This MCP server exposes the user's local OpenDesign workspace to your coding agent.",
        "",
        "Projects are addressed by id (UUID) or by a name substring; omitting `project` uses the",
        "project the user currently has open in OpenDesign (that context expires ~5 minutes after",
        "their last interaction, so re-read `get_active_context` if a call starts failing).",
        "",
        "Working with files:",
        " - `list_projects` to discover what is available on this machine.",
        " - `list_files(project)` for file metadata; `since=<unix-ms>` cheap-polls for changes.",
        " - `get_artifact(project, entry)` pulls the entry file plus everything it references.",
        "   Prefer it over many `get_file` calls.",
        " - `get_file(project, path, offset, limit)` reads one text file by line window; the",
        "   response carries an `[od:file-window ...]` marker when you need to page.",
        " - `create_artifact` writes a new entry file with an artifact manifest; `write_file`",
        "   overwrites existing files; `delete_file` removes one file (nested paths allowed).",
        " - `delete_project` requires an explicit project AND confirm:true — there is no",
        "   active-project fallback because it is irreversible.",
        "",
        "To make OpenDesign GENERATE or refine a design, commission a run — you do not run",
        "skills yourself:",
        " - `create_project` first if you need a fresh project; `start_run` requires one.",
        " - `list_skills` / `list_plugins` to see what you can ask OpenDesign to make.",
        " - `list_agents` when you pass `start_run.agent` — only agents in that list can spawn.",
        " - `start_run(prompt, requestId, [skill], [plugin], [inputs])` returns a runId",
        "   immediately. Reuse the same requestId verbatim if the response is lost.",
        " - `get_run(runId)` polls until the status is terminal; `cancel_run(runId)` stops it.",
        "",
        "Reference material is exposed as MCP resources, not tools — read",
        &format!("`{scheme}://design-systems/<id>/DESIGN.md` for a brand spec and"),
        &format!("`{scheme}://skills/<id>/SKILL.md` for a skill definition."),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 初始化回包的形状：protocolVersion / capabilities / serverInfo 都不能缺。
    #[test]
    fn initialize_reports_identity() {
        let mut session = StdioSession::new("http://127.0.0.1:1".into());
        let line = session
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"t"}}}"#)
            .expect("must reply");
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["result"]["serverInfo"]["name"], json!("opendesigner"));
        assert_eq!(parsed["result"]["protocolVersion"], json!(PROTOCOL_VERSION));
        assert_eq!(parsed["result"]["capabilities"]["tools"]["listChanged"], json!(false));
    }

    /// 通知（没有 id）不回应。
    #[test]
    fn notifications_get_no_reply() {
        let mut session = StdioSession::new("http://127.0.0.1:1".into());
        assert!(session
            .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());
    }

    /// 未初始化就调 tools/list 要被拒（与 SDK 行为一致）。
    #[test]
    fn tools_list_requires_initialize() {
        let mut session = StdioSession::new("http://127.0.0.1:1".into());
        let line = session
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .expect("must reply");
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["error"]["code"], json!(-32002));
    }

    /// 未知方法回 -32601，而不是静默成功。
    #[test]
    fn unknown_method_is_rejected() {
        let mut session = StdioSession::new("http://127.0.0.1:1".into());
        let line = session
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"nope"}"#)
            .expect("must reply");
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["error"]["code"], json!(-32601));
    }

    /// 坏 JSON 回 -32700，不崩进程。
    #[test]
    fn bad_json_is_parse_error() {
        let mut session = StdioSession::new("http://127.0.0.1:1".into());
        let line = session.handle_line("{not json").expect("must reply");
        let parsed: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["error"]["code"], json!(-32700));
    }
}
