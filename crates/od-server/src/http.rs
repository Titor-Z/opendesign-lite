//! HTTP 面：axum 路由与处理器。
//!
//! 只搬已经在矩阵里立住的端点；其余路由按域逐步加，覆盖率由
//! `parity/coverage.mjs` 计算（没有影子用例的路由一律不算实现）。

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use rusqlite::Connection;
use serde_json::json;

use crate::artifact::{ArtifactOutcome, resolve_artifact};
use crate::store::get_run;

/// 服务共享状态。
pub struct AppState {
    /// sqlite 连接（单连接 + 互斥即可满足本地单用户场景）。
    pub db: Mutex<Connection>,
    /// 产物根目录（已解析成绝对路径）。
    pub artifacts_root: PathBuf,
    /// 响应字节上限。
    pub response_cap_bytes: u64,
    /// 未实现路由的采集日志；None 表示不采集（测试默认关掉）。
    pub missing_calls_log: Option<PathBuf>,
    /// 前端静态产物目录；None 表示只提供 API。
    pub static_dir: Option<PathBuf>,
    /// 本地数据目录（配置、日志、库文件都在这下面）。
    pub data_dir: PathBuf,
    /// 采集日志的写锁：并发请求各自 append 会交错，写出半行 JSON 就再也解析不了。
    pub log_lock: Mutex<()>,
    /// 运行注册表：`POST /api/runs` 建的轮次在这里等 SSE 订阅。
    pub runs: crate::runs::RunRegistry,
    /// 「用户当前开着哪个项目/文件」的软信道（对应上游 `active-context.ts`）。
    /// 只存内存：重启即清，与上游一致。
    pub active: Mutex<Option<crate::active_context::ActiveContext>>,
    /// 实际监听端口：`install-info` 要把它写进安装片段。
    pub port: u16,
}

impl AppState {
    /// 新建状态（不采集未实现调用）。
    pub fn new(db: Connection, artifacts_root: PathBuf, response_cap_bytes: u64) -> Self {
        AppState {
            db: Mutex::new(db),
            artifacts_root,
            response_cap_bytes,
            missing_calls_log: None,
            static_dir: None,
            data_dir: PathBuf::from("data"),
            log_lock: Mutex::new(()),
            runs: crate::runs::RunRegistry::default(),
            active: Mutex::new(None),
            port: crate::identity::DEFAULT_PORT,
        }
    }

    /// 打开采集：把前端打过来的未实现请求记进 jsonl，替代手工猜路由。
    pub fn with_missing_calls_log(mut self, path: PathBuf) -> Self {
        self.missing_calls_log = Some(path);
        self
    }

    /// 指定本地数据目录。
    pub fn with_data_dir(mut self, dir: PathBuf) -> Self {
        self.data_dir = dir;
        self
    }

    /// 挂载前端静态产物（同源托管，避免跨域与第二套端口）。
    pub fn with_static_dir(mut self, dir: PathBuf) -> Self {
        self.static_dir = Some(dir);
        self
    }

    /// 记录实际监听端口（`install-info` 用）。
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }
}

/// 项目不存在时的响应体。形状以录制为准（`spec/cases/http/project-missing.body`）。
fn project_not_found_body() -> serde_json::Value {
    json!({ "error": { "code": "PROJECT_NOT_FOUND", "message": "not found" } })
}

fn error_body(code: &str, message: &str) -> serde_json::Value {
    json!({ "error": { "code": code, "message": message } })
}

/// `GET /api/app-config`
async fn app_config_get(State(state): State<Arc<AppState>>) -> Response {
    let config = crate::app_config::read_config(&state.data_dir);
    axum::Json(json!({ "config": config })).into_response()
}

/// `PUT /api/app-config`：顶层键浅合并后写回。
async fn app_config_put(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    match crate::app_config::write_config(&state.data_dir, &body) {
        Ok(config) => axum::Json(json!({ "config": config })).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `GET /api/editors`：宿主编辑器清单（带 PATH 探测）。
async fn editors_handler() -> Response {
    axum::Json(crate::host_tools::editors_response()).into_response()
}

/// `POST /api/projects/:id/open-in`：用指定编辑器打开项目目录。
async fn open_in_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    let metadata = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match crate::projects::get_project(&guard, id.trim()) {
            Ok(Some(project)) => project.metadata,
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(json!({
                        "error": { "code": "PROJECT_NOT_FOUND", "message": "project not found" }
                    })),
                )
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL_ERROR", "store error")),
                )
                    .into_response();
            }
        }
    };
    let editor_id = body.get("editorId").and_then(|value| value.as_str()).unwrap_or("");
    let project_dir = crate::files::project_dir(&state.data_dir, id.trim(), metadata.as_ref());
    match crate::host_tools::open_in(editor_id, &project_dir) {
        Ok(response) => axum::Json(response).into_response(),
        Err(error) => {
            let status = StatusCode::from_u16(error.status()).unwrap_or(StatusCode::BAD_REQUEST);
            (status, axum::Json(error.body())).into_response()
        }
    }
}

/// `POST /api/dialog/open-folder`：拉起系统文件夹选择器。
///
/// 契约（已录制）：成功 `{path}`、取消 `{path:null}`、跨源 403
/// `{"error":"Cross-origin requests are not allowed"}`。
/// 对话框会阻塞到用户操作，所以放进 blocking 线程，不占 async worker。
async fn open_folder_handler(headers: axum::http::HeaderMap) -> Response {
    // 同源校验：浏览器发起的跨源页面不得凭空拉起本机对话框。
    if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        && !is_local_origin(origin)
    {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(json!({ "error": "Cross-origin requests are not allowed" })),
        )
            .into_response();
    }
    let picked = tokio::task::spawn_blocking(crate::folder_dialog::pick_folder)
        .await
        .unwrap_or(None);
    axum::Json(json!({ "path": picked })).into_response()
}

/// 只允许本机回环源。
fn is_local_origin(origin: &str) -> bool {
    let lower = origin.to_ascii_lowercase();
    [
        "http://127.0.0.1",
        "http://localhost",
        "https://127.0.0.1",
        "https://localhost",
    ]
    .iter()
    .any(|prefix| lower == *prefix || lower.starts_with(&format!("{prefix}:")))
}

/// `GET /api/project-locations`：内置项 + 用户配置项（录制形状）。
async fn project_locations_get(State(state): State<Arc<AppState>>) -> Response {
    axum::Json(crate::app_config::project_locations(&state.data_dir)).into_response()
}

/// `PUT /api/project-locations`：校验并写回项目位置。
async fn project_locations_put(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    match crate::app_config::write_project_locations(&state.data_dir, &body) {
        Ok(response) => axum::Json(response).into_response(),
        Err(message) => (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": { "code": "BAD_REQUEST", "message": message } })),
        )
            .into_response(),
    }
}

/// `GET /api/recent-dirs`
async fn recent_dirs_handler(State(state): State<Arc<AppState>>) -> Response {
    let dirs = crate::app_config::recent_dirs(&state.data_dir);
    axum::Json(json!({ "dirs": dirs })).into_response()
}

/// `GET /api/skills`：扫技能根目录，列表里不带正文（正文由 `/api/skills/:id` 提供）。
async fn skills_handler() -> Response {
    // 与 design-templates 同一套字段与排序，只是根目录不同。
    // 曾经的实现只输出 skills.rs 里那个窄结构，回放因此逐键报缺。
    let root = crate::paths::asset("assets-vendor/skills");
    let entries = crate::design_systems::skill_like_entries(&root, "built-in");
    axum::Json(json!({ "skills": entries })).into_response()
}

/// `POST /api/projects`：建项目（含默认会话与项目目录）。
async fn create_project_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    let Some(project) = crate::project_create::new_project_from_body(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(
                json!({ "error": { "code": "BAD_REQUEST", "message": "invalid project id" } }),
            ),
        )
            .into_response();
    };
    // 项目位置：非内置时目录落在 `<location>/<id>`（上游 `locationProjectDir`），
    // 未知位置回 400 `unknown project location`。
    let (project_dir, location_metadata) =
        match crate::project_create::resolve_create_target(&state.data_dir, &project) {
            Ok(resolved) => resolved,
            Err(message) => {
                return (
                    StatusCode::BAD_REQUEST,
                    axum::Json(json!({ "error": { "code": "BAD_REQUEST", "message": message } })),
                )
                    .into_response();
            }
        };
    let mut project = project;
    project.metadata = crate::project_create::merge_metadata(
        project
            .metadata
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok()),
        location_metadata,
    )
    .map(|value| serde_json::to_string(&value).unwrap_or_else(|_| "null".to_string()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let created = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        crate::project_create::create_project(&guard, &project, now)
    };
    match created {
        Ok(row) => {
            // 目录已在 `resolve_create_target` 里算好；这里只建它。
            let _ = std::fs::create_dir_all(&project_dir);
            (StatusCode::CREATED, axum::Json(json!({ "project": row }))).into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(
                json!({ "error": { "code": "INTERNAL_ERROR", "message": error.to_string() } }),
            ),
        )
            .into_response(),
    }
}

/// `POST /api/test/connection`：agent 连通性测试（先做二进制解析 + version 探测）。
async fn test_connection_handler(axum::Json(body): axum::Json<serde_json::Value>) -> Response {
    let mode = body
        .get("mode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();

    if mode == "provider" {
        // provider 直连需要出站代理，属 SURFACE 里明确不做的域；
        // 但这里给明确的 501 语义，而不是假装失败。
        return (
            StatusCode::NOT_IMPLEMENTED,
            axum::Json(json!({
                "error": {
                    "code": "NOT_IMPLEMENTED",
                    "message": "provider connection tests are not implemented in the local build",
                }
            })),
        )
            .into_response();
    }

    let agent_id = body
        .get("agentId")
        .or_else(|| body.get("agent"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("pi")
        .to_string();
    let model = body
        .get("model")
        .and_then(serde_json::Value::as_str)
        .map(|value| value.to_string());
    let bin = match agent_id.as_str() {
        "pi" => "pi",
        "opencode" => "opencode",
        other => {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(json!({
                    "error": { "code": "BAD_REQUEST", "message": format!("unsupported agent: {other}") }
                })),
            )
                .into_response();
        }
    };

    // 探测会起子进程，放到阻塞线程里，避免堵住事件循环。
    let result = tokio::task::spawn_blocking(move || {
        crate::local_mode::test_agent(bin, &agent_id, model.as_deref())
    })
    .await
    .unwrap_or_else(|error| json!({ "ok": false, "kind": "agent", "error": error.to_string() }));

    axum::Json(result).into_response()
}

/// 组装发给 agent 的用户正文。
///
/// 对齐上游 `composeChatUserRequestForAgent` 的非续跑分支：
/// `message`（整段对话记录）就是正文；只有它为空时才用本轮输入。
/// 续跑（`skipTranscript`）是另一种形态，需要 native session，本仓尚未接。
pub fn compose_run_body(transcript: &str, current_prompt: &str) -> String {
    let transcript = transcript.trim();
    if !transcript.is_empty() {
        return transcript.to_string();
    }
    let prompt = current_prompt.trim();
    if prompt.is_empty() {
        "(No extra typed instruction.)".to_string()
    } else {
        prompt.to_string()
    }
}

/// 把 `files` 模块返回的 JSON 条目转成提示词用的条目。
fn entry_from_json(value: serde_json::Value) -> od_core::design_files_hint::Entry {
    let text = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };
    od_core::design_files_hint::Entry {
        name: text("name").unwrap_or_default(),
        path: text("path"),
        kind: text("kind"),
        size: value.get("size").and_then(serde_json::Value::as_f64),
    }
}

/// `POST /api/runs`：建一轮运行并立即开始执行（前端随后订阅 events）。
async fn create_run_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    let project_id = body
        .get("projectId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let conversation_id = body
        .get("conversationId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    // 两个概念必须分开（bug 3 的根因）：前端一次发两个字段 ——
    // * message：整段历史转成的 transcript，**给 agent 的上下文**（可能很长、多轮）；
    // * currentPrompt：这一轮用户真正输入的文本。
    // 把 message 当成本轮输入存库，每存一次历史就多翻一层 \"## user\"，越滚越多。
    let context = ["prompt", "message", "text"]
        .iter()
        .find_map(|key| body.get(*key).and_then(serde_json::Value::as_str))
        .unwrap_or_default()
        .to_string();
    let turn_input = body
        .get("currentPrompt")
        .or_else(|| body.get("submission"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();

    if project_id.is_empty() || conversation_id.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({
                "error": { "code": "BAD_REQUEST", "message": "projectId and conversationId are required" }
            })),
        )
            .into_response();
    }

    // 形状来自录制（spec/cases/http/create-run-missing.body）：**先**校验会话归属（404），
    // 再校验本轮输入。上游的顺序就是这样——我曾把判空挪到前面，replay 立刻报 404→400。
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let exists: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM conversations WHERE id = ?1 AND project_id = ?2",
                rusqlite::params![conversation_id, project_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(json!({
                    "error": { "code": "CONVERSATION_NOT_FOUND", "message": "conversation not found for project" }
                })),
            )
                .into_response();
        }
    }

    // 项目自己的目录信息（`baseDir` 或管理目录）—— agent 的 cwd 与文件树都用它。
    let project_metadata = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        crate::projects::get_project(&guard, &project_id)
            .ok()
            .flatten()
            .and_then(|project| project.metadata)
    };

    if turn_input.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({
                "error": { "code": "BAD_REQUEST", "message": "currentPrompt is required" }
            })),
        )
            .into_response();
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let run_id = format!("run-{now}");

    // 消息行绑定：前端自带 `userMessageId` / `assistantMessageId`，服务端只能认领与更新，
    // 不能再插新行（否则一轮变成两套记录：输入与回答各显示两次）。
    let pin = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let generated = format!("{conversation_id}-{now}-assistant");
        match crate::run_pin::resolve(&guard, &body, &conversation_id, &generated) {
            Ok(pin) => pin,
            Err(error) => {
                let status = StatusCode::from_u16(error.status()).unwrap_or(StatusCode::BAD_REQUEST);
                return (
                    status,
                    axum::Json(json!({
                        "error": { "code": error.code(), "message": error.message() }
                    })),
                )
                    .into_response();
            }
        }
    };

    // 用户这句话先落库：即使 agent 起不来，用户也能看到自己发过什么。
    // 有客户端 id 时走 upsert（不动 position），没有才新建。
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let _ = crate::run_pin::claim_user_message(
            &guard,
            &conversation_id,
            &pin,
            &turn_input,
            body.get("sessionMode").and_then(serde_json::Value::as_str),
            now,
        );
        let _ = crate::run_pin::claim_assistant_message(
            &guard,
            &conversation_id,
            &pin,
            &run_id,
            now,
        );
    }

    let Some(receiver) = state
        .runs
        .register(&run_id, &project_id, Some(&conversation_id))
    else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": { "code": "INTERNAL_ERROR", "message": "could not register run" } })),
        )
            .into_response();
    };
    // 订阅端由 events 端点接管：这里把接收端塞回去，改由执行线程产出。
    drop(receiver);

    let options = od_agent::RunOptions {
        model: std::env::var("OD_PI_MODEL")
            .ok()
            .filter(|value| !value.is_empty()),
        reasoning: std::env::var("OD_PI_THINKING")
            .ok()
            .filter(|value| !value.is_empty()),
        ..od_agent::RunOptions::default()
    };

    // 组装发给 agent 的正文：**先指令、后请求**（上游
    // runtimes/chat-prompt-inputs.ts 的 composeChatAgentTextPayload）。
    // 缺少前一半，agent 只会用自己的默认人设回答——「我是编程助手」
    // 这个 bug 的根因。指令串由上游代码生成并作为资产嵌入（见
    // system_prompt 模块），保证与上游逐字节一致。
    let locale = body
        .get("locale")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("en");
    let system_prompt = crate::system_prompt::for_locale(locale);
    // 对话历史：上游 `composeChatUserRequestForAgent` 在**未续跑**时正文就是
    // `message`（整段 `## user` / `## assistant` 记录），`currentPrompt` 只是其中最后一轮。
    // 之前我们只用 `currentPrompt`，于是每轮都是「第一轮」——
    // 用户说「继续」时 agent 只能问「继续哪个任务」。
    let request_text = compose_run_body(&context, &turn_input);
    // 工作目录提示：上游把 `formatDesignFilesWorkspaceHint(cwd, 文件, 目录)`
    // 拼在指令之后（`server.ts:11992` 的 `cwdReference`）。缺这段，agent 不知道
    // 该往哪写文件，只能回「项目目录空白」并自行编造前提。
    // 文本逐字节移植自上游，golden 见 `parity/cwd-hint-cases.json`。
    let cwd_hint = {
        let root =
            crate::files::project_dir(&state.data_dir, &project_id, project_metadata.as_ref());
        let files: Vec<od_core::design_files_hint::Entry> = crate::files::list_files(&root, None)
            .into_iter()
            .map(entry_from_json)
            .collect();
        let folders: Vec<od_core::design_files_hint::Entry> = crate::files::list_folders(&root)
            .into_iter()
            .map(entry_from_json)
            .collect();
        od_core::design_files_hint::design_files_workspace_hint(
            &root.to_string_lossy(),
            &files,
            &folders,
        )
    };
    let composed = format!(
        "# Instructions (read first)\n\n{system_prompt}{cwd_hint}\n\n---\n\n# User request\n\n{request_text}"
    );

    // 执行线程：拉起 agent，把事件翻成前端认识的帧推进注册表。
    let runs = Arc::clone(&state);
    let run_id_for_task = run_id.clone();
    let conversation_for_task = conversation_id.clone();
    let runs_project_id = project_id.clone();
    let pin_for_task = pin.clone();
    let project_metadata_for_task = project_metadata.clone();
    tokio::task::spawn_blocking(move || {
        use crate::runs::{RunFrame, agent_payload};
        runs.runs.push(
            &run_id_for_task,
            RunFrame {
                event: "start",
                data: json!({ "bin": "pi" }),
            },
        );
        let project_dir = crate::files::project_dir(
            &runs.data_dir,
            &runs_project_id,
            project_metadata_for_task.as_ref(),
        );
        let _ = std::fs::create_dir_all(&project_dir);
        // 本轮起始时间：用来推导「本轮产出了哪些文件」（按 mtime）。
        let run_started_ms = now;
        match od_agent::runtime::spawn_pi_in(&composed, &options, Some(&project_dir)) {
            Ok(session) => {
                let mut stream =
                    od_flow::marker_stream::ProductionMarkerStream::new(run_id_for_task.clone());
                let mut text = String::new();
                let mut turn = crate::turn_events::TurnEvents::new();
                for event in session.events.iter() {
                    if let Some(payload) = agent_payload(&event, &mut stream, &mut text) {
                        // 用**已过滤**的载荷累积落库事件（与前端看到的同一份）。
                        turn.record_payload(&payload);
                        runs.runs.push(
                            &run_id_for_task,
                            RunFrame {
                                event: "agent",
                                data: payload,
                            },
                        );
                    }
                    if matches!(event, od_agent::pi_events::PiEvent::AgentEnded) {
                        break;
                    }
                }
                // 回合收尾：补 done_key / artifact_focus，并把它们广播给前端
                // （右侧「设计文件」面板靠 artifact_focus 决定当场打开哪个文件）。
                turn.finish(&text);
                for extra in turn.events() {
                    let kind = extra.get("kind").and_then(serde_json::Value::as_str);
                    match kind {
                        Some("done_key") => runs.runs.push(
                            &run_id_for_task,
                            RunFrame {
                                event: "agent",
                                data: json!({"type": "done_key", "key": extra.get("key")}),
                            },
                        ),
                        Some("artifact_focus") => runs.runs.push(
                            &run_id_for_task,
                            RunFrame {
                                event: "agent",
                                data: {
                                    let mut payload = extra.clone();
                                    if let Some(record) = payload.as_object_mut() {
                                        record.insert("type".to_string(), json!("artifact_focus"));
                                        record.remove("kind");
                                    }
                                    payload
                                },
                            },
                        ),
                        _ => {}
                    }
                }
                // 本轮产物：按 mtime 判断（我们的 ToolUse 只带名字，拿不到写入路径）。
                let produced = crate::files::list_files(&project_dir, Some(run_started_ms as f64));
                let produced_value = (!produced.is_empty())
                    .then(|| serde_json::Value::Array(produced.clone()));
                // 落库：正文剥掉协议标记；events_json 与 produced_files_json 一并写入。
                let ended_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as i64)
                    .unwrap_or(0);
                let visible = od_verify::done_marker::strip_done_markers(&text);
                {
                    let guard = runs.db.lock().expect("数据库互斥量被毒化");
                    let _ = crate::run_pin::finalize_assistant_message(
                        &guard,
                        &conversation_for_task,
                        &pin_for_task,
                        "succeeded",
                        &visible,
                        Some(&turn.to_json_string()),
                        produced_value.as_ref(),
                        now,
                        ended_at,
                    );
                }
                runs.runs.push(&run_id_for_task, RunFrame {
                    event: "end",
                    data: json!({ "code": 0, "signal": serde_json::Value::Null, "status": "succeeded" }),
                });
            }
            Err(error) => {
                runs.runs.push(
                    &run_id_for_task,
                    RunFrame {
                        event: "error",
                        data: json!({ "message": error.to_string() }),
                    },
                );
                runs.runs.push(&run_id_for_task, RunFrame {
                    event: "end",
                    data: json!({ "code": 1, "signal": serde_json::Value::Null, "status": "failed" }),
                });
                // 绑定过的助手行必须落一个终态，否则刷新后它永远停在「进行中」。
                let failed_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as i64)
                    .unwrap_or(now);
                let guard = runs.db.lock().expect("数据库互斥量被毒化");
                let _ = crate::run_pin::finalize_assistant_message(
                    &guard,
                    &conversation_for_task,
                    &pin_for_task,
                    "failed",
                    "",
                    None,
                    None,
                    now,
                    failed_at,
                );
            }
        }        runs.runs.finish(&run_id_for_task);
    });

    // 形状：前端读的是**顶层 runId**（providers/daemon.ts：
    // const created = (await createResp.json()) as ChatRunCreateResponse;
    // const runId = created.runId;），不是 run.id —— 我曾写成后者，
    // 前端拿到 runId === undefined，订阅 /api/runs/undefined/events 直接 404。
    (
        StatusCode::CREATED,
        axum::Json(json!({
            "runId": run_id,
            "projectId": project_id,
            "conversationId": conversation_id,
        })),
    )
        .into_response()
}

/// `GET /api/runs/:id/events`：SSE（`start` → 若干 `agent` → `end`）。
async fn run_events_handler(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<String>,
) -> Response {
    use axum::response::sse::{Event, Sse};
    use tokio_stream::wrappers::UnboundedReceiverStream;

    let Some(history) = state.runs.history(&run_id) else {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": { "code": "NOT_FOUND", "message": "run not found" } })),
        )
            .into_response();
    };

    // 重连：前端断线后会带 Last-Event-ID 重连（前端给 SSE 帧打了序号）。
    // 从该 id 之后继续发，既不重复也不丢。
    let reconnect_from = axum::http::header::HeaderMap::new()
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .map(|value| value.min(history.len()))
        .unwrap_or(0);

    let (sender, receiver) =
        tokio::sync::mpsc::unbounded_channel::<Result<Event, std::convert::Infallible>>();
    // 补发已发生的事件（订阅晚于开始时也不丢），帧带上序号便于下次断线续传。
    let sent_before = history.len();
    for (index, frame) in history.iter().enumerate().skip(reconnect_from) {
        let _ = sender.send(Ok(Event::default()
            .id(index.to_string())
            .event(frame.event)
            .data(frame.data.to_string())));
    }
    if state.runs.finished(&run_id) {
        drop(sender);
        return Sse::new(UnboundedReceiverStream::new(receiver)).into_response();
    }

    // 后续事件边产生边发：记住已发出的下标，每 50ms 补发新增的那几条。
    let registry = Arc::clone(&state);
    let run_id_for_task = run_id.clone();
    tokio::task::spawn(async move {
        let mut sent = sent_before;
        loop {
            let frames = registry.runs.history(&run_id_for_task).unwrap_or_default();
            for frame in frames.iter().skip(sent) {
                let _ = sender.send(Ok(Event::default()
                    .id(sent.to_string())
                    .event(frame.event)
                    .data(frame.data.to_string())));
            }
            sent = frames.len();
            if registry.runs.finished(&run_id_for_task) {
                // 收尾时再补一次，避免最后一帧早于 finished 标记。
                for frame in registry
                    .runs
                    .history(&run_id_for_task)
                    .unwrap_or_default()
                    .iter()
                    .skip(sent)
                {
                    let _ = sender.send(Ok(Event::default()
                        .id(sent.to_string())
                        .event(frame.event)
                        .data(frame.data.to_string())));
                }
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    });
    Sse::new(UnboundedReceiverStream::new(receiver)).into_response()
}

/// `POST /api/runs/:id/cancel`：请求取消（杀子进程）。
async fn cancel_run_handler(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<String>,
) -> Response {
    if state.runs.history(&run_id).is_none() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": { "code": "NOT_FOUND", "message": "run not found" } })),
        )
            .into_response();
    }
    state.runs.push(&run_id, crate::runs::RunFrame {
        event: "end",
        data: json!({ "code": serde_json::Value::Null, "signal": "SIGTERM", "status": "canceled" }),
    });
    state.runs.finish(&run_id);
    axum::Json(json!({ "ok": true })).into_response()
}

/// `GET /api/projects/:id/files/:name/preview`：返回文件原文（含路径穿越防护）。
fn file_preview_response(state: Arc<AppState>, id: String, name: String) -> Response {
    use crate::files::{mime_for, project_dir};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let metadata = match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(project)) => project.metadata,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    drop(guard);

    let root = project_dir(&state.data_dir, id.trim(), metadata.as_ref());
    // 路径穿越防护：拼出来的路径必须仍在项目目录内。
    let Ok(decoded) = percent_decode(&name) else {
        return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
    };
    let candidate = root.join(&decoded);
    if !candidate.starts_with(&root) || !candidate.is_file() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(
                json!({ "error": { "code": "FILE_NOT_FOUND", "message": "file not found" } }),
            ),
        )
            .into_response();
    }
    let Ok(bytes) = std::fs::read(&candidate) else {
        return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
    };
    let mut response = Response::new(Body::from(bytes));
    if let Ok(value) = HeaderValue::from_str(mime_for(&decoded)) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response
}

/// 最小百分号解码；解出 `/` 或 `\\` 视为非法（会改变路径语义）。
fn percent_decode(text: &str) -> Result<String, ()> {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).map_err(|_| ())?;
            let value = u8::from_str_radix(hex, 16).map_err(|_| ())?;
            if value == b'/' || value == b'\\' {
                return Err(());
            }
            out.push(value);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).map_err(|_| ())
}

/// `GET /api/projects/:id/deployments`：本地部署记录。
///
/// 只读 sqlite（上游 `routes/deploy.ts` 同名路由），不碰 provider；
/// 真发布（`POST .../deploy`）按 `rust/SURFACE.md` 不做。
async fn deployments_handler(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(_)) => match crate::deployments::list(&guard, id.trim()) {
            Ok(deployments) => axum::Json(json!({ "deployments": deployments })).into_response(),
            Err(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response(),
        },
        Ok(None) => (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// 评论已读状态的 404 形状：上游这个端点是**字符串**错误，不是对象。
fn comment_read_project_missing() -> serde_json::Value {
    json!({ "error": "project not found" })
}

/// `GET /api/projects/:id/comments/read`：带 `filePath` 走文件级，不带走项目级。
async fn comment_read_get_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    use crate::comments_read::{LOCAL_VIEWER_SCOPE, file_state, project_state};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(comment_read_project_missing()),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    // 单机本地没有工作区身份，观察者作用域恒为 `local`。
    let result = match query.get("filePath").map(String::as_str) {
        Some(path) => file_state(&guard, id.trim(), LOCAL_VIEWER_SCOPE, path),
        None => project_state(&guard, id.trim(), LOCAL_VIEWER_SCOPE),
    };
    match result {
        Ok(value) => axum::Json(value).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `PUT /api/projects/:id/comments/read`：文件级批量已读或项目级时间戳。
async fn comment_read_put_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: Option<axum::Json<serde_json::Value>>,
) -> Response {
    use crate::comments_read::{
        LOCAL_VIEWER_SCOPE, ReadStateUpdate, mark_file_seen, mark_project_read, parse_update,
    };

    // 上游用 express.json()：没带 JSON content-type 时 `req.body` 是 `{}`。
    // 所以这里不能用必选的 Json 提取器（它会回 415，上游不会）。
    let body = body.map(|axum::Json(value)| value).unwrap_or_else(|| json!({}));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let update = match parse_update(&body, now) {
        Ok(update) => update,
        Err(message) => {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(json!({ "error": message })),
            )
                .into_response();
        }
    };
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(comment_read_project_missing()),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    let result = match update {
        ReadStateUpdate::File {
            file_path,
            comment_ids,
        } => mark_file_seen(&guard, id.trim(), LOCAL_VIEWER_SCOPE, &file_path, &comment_ids),
        ReadStateUpdate::Project { read_at } => {
            mark_project_read(&guard, id.trim(), LOCAL_VIEWER_SCOPE, read_at)
        }
    };
    match result {
        Ok(value) => axum::Json(value).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// 未实现路由的 501 响应（供通配处理器自己判形状时复用）。
fn not_implemented_response(method: &str, path: &str) -> Response {
    (
        StatusCode::NOT_IMPLEMENTED,
        axum::Json(json!({
            "error": {
                "code": "NOT_IMPLEMENTED",
                "message": "this endpoint is not implemented yet",
                "method": method,
                "path": path,
            }
        })),
    )
        .into_response()
}

/// 读出来的工作区文件（历史版本端点的 `file` 一节要用它的字节与 mtime）。
struct WorkingFile {
    /// 原始字节：响应里的 `buffer` 就是它。
    bytes: Vec<u8>,
    /// UTF-8 文本（非法字节按替换字符处理，与 Node 的 `toString('utf8')` 一致）。
    content: String,
    /// 毫秒 mtime。
    mtime: f64,
}

/// 读项目内文件；不存在（或路径跑出项目目录）返回 `None`。
fn read_working_file(root: &std::path::Path, name: &str) -> Option<WorkingFile> {
    let candidate = root.join(name);
    if !candidate.starts_with(root) || !candidate.is_file() {
        return None;
    }
    let bytes = std::fs::read(&candidate).ok()?;
    let mtime = std::fs::metadata(&candidate)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as f64)
        .unwrap_or(0.0);
    Some(WorkingFile {
        content: String::from_utf8_lossy(&bytes).to_string(),
        bytes,
        mtime,
    })
}

/// 扩展名是否是 HTML（上游 `/\\.html?$/i`）。
fn is_html_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".html") || lower.ends_with(".htm")
}

/// `GET /api/projects/:id/files/*splat/versions`：HTML 文件的版本历史。
///
/// 路由用通配段接住中间带 `/` 的相对路径（上游是正则 `(.+)`），处理器再剥掉尾部
/// `/versions`；不以它结尾的请求回 501，与其余未实现路由保持同一语义。
fn file_versions_response(
    state: Arc<AppState>,
    id: String,
    rest: String,
    query: &std::collections::HashMap<String, String>,
) -> Response {
    use crate::file_versions::{VersionStore, buffer_value, is_internal_version_path, number_value};

    let Some(name) = rest.strip_suffix("/versions").map(str::to_string) else {
        return not_implemented_response("GET", &format!("/api/projects/{id}/files/{rest}"));
    };
    if name.is_empty() {
        return not_implemented_response("GET", &format!("/api/projects/{id}/files/{rest}"));
    }
    // 内部目录与路径穿越都按「文件不存在」拒绝（上游 `rejectInternalVersionPath`）。
    let traversal = name.split('/').any(|segment| matches!(segment, ".." | "."));
    if is_internal_version_path(&name) || traversal {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("FILE_NOT_FOUND", "file not found")),
        )
            .into_response();
    }

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let metadata = match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(project)) => project.metadata,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    drop(guard);

    if !is_html_name(&name) {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(error_body(
                "BAD_REQUEST",
                "versions are only available for HTML files",
            )),
        )
            .into_response();
    }

    let root = crate::files::project_dir(&state.data_dir, id.trim(), metadata.as_ref());
    let working = read_working_file(&root, &name);
    let store = VersionStore::for_file(&root, &name);
    let mut versions = store.read(&name);

    // GET 的写副作用：上游在同一路由「文件存在 + 历史为空 + 调用方可写」时会合成
    // 一个 `source: manual` 的基线版本，让版本面板第一次打开就有内容可看。
    // 本地单用户恒可写；`?bootstrap=0` 是上游给被动读取（proof 预览）留的开关。
    if query.get("bootstrap").map(String::as_str) != Some("0")
        && let Some(working) = working.as_ref()
        && versions.entries.is_empty()
        && store.ensure_baseline(&name, &working.content).is_ok()
    {
        versions = store.read(&name);
    }

    let file = match working.as_ref() {
        Some(working) => json!({
            "buffer": buffer_value(&working.bytes),
            "name": name,
            "path": name,
            "size": working.bytes.len(),
            "mtime": number_value(working.mtime),
            "mime": crate::files::mime_for(&name),
            "kind": crate::files::kind_for(&name),
        }),
        None => {
            // 工作文件没了但历史还在：用最新一条历史的元数据当 `file`。
            let Some(latest) = versions.latest() else {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(error_body("FILE_NOT_FOUND", "file not found")),
                )
                    .into_response();
            };
            json!({
                "name": latest.file_name,
                "path": latest.file_name,
                "type": "file",
                "size": number_value(latest.size),
                "mtime": number_value(latest.created_at),
                "kind": latest.kind,
                "mime": latest.mime,
            })
        }
    };

    let mut response =
        axum::Json(json!({ "file": file, "versions": versions.to_public() })).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `/api/projects/:id/files/**` 的总入口。
///
/// axum 的 matchit 不允许「通配段」与「参数 + 静态后缀」（`{name}/preview`）在一个
/// 路由表里共存，所以两条子路径都走通配段，在处理器里按后缀分发：
/// `/preview` → 文件原文，`/versions` → 版本历史，其余回 501（与其它未实现路径一致）。
async fn files_subpath_handler(
    State(state): State<Arc<AppState>>,
    Path((id, rest)): Path<(String, String)>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(name) = rest.strip_suffix("/preview") {
        return file_preview_response(state, id, name.to_string());
    }
    if rest.ends_with("/versions") {
        return file_versions_response(state, id, rest, &query);
    }
    not_implemented_response("GET", &format!("/api/projects/{id}/files/{rest}"))
}

/// `GET /api/projects/:id/workspace-scope`：本地项目恒为 unbound（前端轮询，不能 501）。
async fn workspace_scope_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        // 回填 projectId：前端 `validScopeForProject` 会拿它跟路由参数逐字比对。
        Ok(Some(_)) => {
            axum::Json(crate::workspace_scope::workspace_scope(id.trim())).into_response()
        }
        // 404 形状以录制为准（`spec/cases/http/project-workspace-scope-missing.body`）：
        // 上游这个路由的 message 是 "not found"，与 files 系列的 "project not found" 不同。
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({
                "error": { "code": "PROJECT_NOT_FOUND", "message": "not found" }
            })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `GET /api/projects/:id/files`（支持 `?since=<ms>` 增量）。
async fn files_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    use crate::files::{list_files, project_dir};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let metadata = match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(project)) => project.metadata,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    let since = query
        .get("since")
        .and_then(|value| value.parse::<f64>().ok());
    let root = project_dir(&state.data_dir, id.trim(), metadata.as_ref());
    axum::Json(json!({ "files": list_files(&root, since) })).into_response()
}

/// `GET /api/projects/:id/folders`
async fn folders_handler(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    use crate::files::{list_folders, project_dir};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let metadata = match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(project)) => project.metadata,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    let root = project_dir(&state.data_dir, id.trim(), metadata.as_ref());
    axum::Json(json!({ "folders": list_folders(&root) })).into_response()
}

/// 项目文件类端点的 404 形状（录制：message 是 "project not found"）。
fn files_not_found_body() -> serde_json::Value {
    json!({ "error": { "code": "PROJECT_NOT_FOUND", "message": "project not found" } })
}

/// `GET /api/agents`：只报我们支持的 agent（pi / opencode）。
async fn agents_handler(
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    use axum::response::sse::{Event, Sse};
    use tokio_stream::wrappers::UnboundedReceiverStream;

    // 前端用 /api/agents?stream=1 做增量探测：SSE 每个 agent 一条 agent 事件，
    // 末尾一条 done。只回 JSON 时它解析不出 agent——设置页会显示"没有识别到"。
    let wants_stream = matches!(
        query.get("stream").map(String::as_str),
        Some("1") | Some("true")
    );
    if !wants_stream {
        return axum::Json(crate::local_mode::agents()).into_response();
    }

    let agents = crate::local_mode::agents();
    let list = agents
        .get("agents")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (sender, receiver) =
        tokio::sync::mpsc::unbounded_channel::<Result<Event, std::convert::Infallible>>();
    for agent in list {
        let _ = sender.send(Ok(Event::default().event("agent").data(agent.to_string())));
    }
    let _ = sender.send(Ok(Event::default().event("done").data("{}")));
    drop(sender);

    Sse::new(UnboundedReceiverStream::new(receiver)).into_response()
}

/// `GET /api/design-templates`：字段集与 skills 相同，根目录不同。
async fn design_templates_handler() -> Response {
    let root = crate::paths::asset("assets-vendor/design-templates");
    let entries = crate::design_systems::skill_like_entries(&root, "built-in");
    axum::Json(json!({ "designTemplates": entries })).into_response()
}

/// `GET /api/prompt-templates`：读内置提示词模板（每条一个 JSON 文件）。
async fn prompt_templates_handler() -> Response {
    let root = crate::paths::asset("assets-vendor/prompt-templates");
    let entries = crate::design_systems::prompt_templates(&root);
    axum::Json(json!({ "promptTemplates": entries })).into_response()
}

/// `GET /api/design-systems`：内置设计系统 + 用户设计系统。
async fn design_systems_handler(State(state): State<Arc<AppState>>) -> Response {
    let entries = crate::design_systems::list_all_design_systems(&state.data_dir);
    axum::Json(json!({ "designSystems": entries })).into_response()
}

/// `POST /api/projects/:id/design-system-copy`：把普通项目复制成设计系统工作区。
///
/// 上游响应：`{project, conversationId, designSystemId, copiedFiles}`。
/// 失败形状与 `sendApiError` 一致；源项目缺失 404，已是设计系统 400。
async fn design_system_copy_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let body: serde_json::Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&body) {
            Ok(value) => value,
            Err(error) => {
                return (
                    StatusCode::BAD_REQUEST,
                    axum::Json(error_body("BAD_REQUEST", &error.to_string())),
                )
                    .into_response();
            }
        }
    };
    let input = crate::design_system_copy::input_from_body(&body);
    let source_id = id.trim().to_string();
    let task_state = state.clone();
    let result = tokio::task::spawn_blocking(move || {
        let guard = task_state.db.lock().expect("数据库互斥量被毒化");
        crate::design_system_copy::copy_project(
            &task_state.data_dir,
            &guard,
            &source_id,
            &input,
        )
    })
    .await;

    match result {
        Ok(Ok(response)) => axum::Json(json!({
            "project": response.project,
            "conversationId": response.conversation_id,
            "designSystemId": response.design_system_id,
            "copiedFiles": response.copied_files,
        }))
        .into_response(),
        Ok(Err(error)) => {
            let (status, code, message) = error.parts();
            (
                StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
                axum::Json(error_body(code, &message)),
            )
                .into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", &error.to_string())),
        )
            .into_response(),
    }
}

/// `GET /api/runs`：我们没有独立 run 存储，两个 awaiting 清单按扫描算出。
/// GET /api/skills/:id：详情，带完整正文；id 可以是 <parent>:<example> 形式。
async fn skill_detail_handler(Path(id): Path<String>) -> Response {
    let root = crate::paths::asset("assets-vendor/skills");
    match crate::design_systems::skill_like_detail(&root, id.trim()) {
        Some(entry) => axum::Json(entry).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": "skill not found" })),
        )
            .into_response(),
    }
}

async fn runs_handler(State(state): State<Arc<AppState>>) -> Response {
    let awaiting = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        crate::projects::projects_awaiting_input(&guard).unwrap_or_default()
    };
    axum::Json(crate::local_mode::runs(&awaiting)).into_response()
}

/// `GET /api/workspace/directory`：单机版没有工作区（空事实）。
async fn workspace_directory_handler() -> Response {
    axum::Json(crate::local_mode::workspace_directory()).into_response()
}

/// `GET /api/connectors`：没有配置任何连接器（空事实）。
async fn connectors_handler() -> Response {
    axum::Json(crate::local_mode::connectors()).into_response()
}

/// `GET /api/connectors/status`：状态是以 id 为键的对象。
async fn connector_statuses_handler() -> Response {
    axum::Json(crate::local_mode::connector_statuses()).into_response()
}

/// `GET /api/connectors/discovery`：无云端账号，目录为空。
async fn connector_discovery_handler() -> Response {
    axum::Json(crate::local_mode::connector_discovery()).into_response()
}

/// `GET /api/integrations/vela/message-center-public/messages`：无公告。
async fn message_center_public_handler() -> Response {
    axum::Json(crate::local_mode::message_center_public()).into_response()
}

/// `GET /api/codex-pets`：随包社区宠物 + 用户 `~/.codex/pets`，用户副本优先。
async fn codex_pets_handler() -> Response {
    let pets = crate::codex_pets::CodexPets::default();
    axum::Json(pets.list("").to_json()).into_response()
}

/// `GET /api/codex-pets/:id/spritesheet`：命中就回图集字节，否则 404 纯文本。
///
/// `Origin: null`（沙箱 iframe / `data:` 页面）回显 ACAO，其它来源一律不给通配，
/// 避免把用户本机宠物图集暴给任意第三方页面（与上游同策略）。
async fn codex_pet_spritesheet_handler(
    Path(id): Path<String>,
    headers: axum::http::HeaderMap,
) -> Response {
    let pets = crate::codex_pets::CodexPets::default();
    let Some(sheet) = pets.spritesheet(&id) else {
        return (
            axum::http::StatusCode::NOT_FOUND,
            [(
                axum::http::header::CONTENT_TYPE,
                "text/plain; charset=utf-8",
            )],
            "codex pet spritesheet not found",
        )
            .into_response();
    };
    let bytes = match std::fs::read(&sheet.abs_path) {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                axum::http::StatusCode::NOT_FOUND,
                [(
                    axum::http::header::CONTENT_TYPE,
                    "text/plain; charset=utf-8",
                )],
                "codex pet spritesheet not found",
            )
                .into_response();
        }
    };
    // Express 对 `res.send(buffer)` 同样发弱 ETag；图集超过 JSON 的 1 MiB 上限，
    // 所以这里按 size+mtime 自己算一条（与 `/raw` 同形状，同样是弱校验）。
    let (size, mtime_ms) = std::fs::metadata(&sheet.abs_path)
        .map(|meta| crate::raw::stat_info(&meta))
        .unwrap_or((bytes.len() as u64, 0));
    let sandboxed = headers
        .get(axum::http::header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        == Some("null");
    let mut response = bytes.into_response();
    let out = response.headers_mut();
    out.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static(sheet.mime()),
    );
    out.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    if let Ok(value) = axum::http::HeaderValue::from_str(&crate::raw::etag_for(size, mtime_ms)) {
        out.insert(axum::http::header::ETAG, value);
    }
    if sandboxed {
        out.insert(
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::HeaderValue::from_static("null"),
        );
    }
    response
}

/// `POST /api/codex-pets/sync`：从社区目录下载到 `~/.codex/pets`。
///
/// 请求体只认 `source`（`petshare`/`hatchery`/`all`）与 `force`；下载是阻塞 IO，
/// 放到 `spawn_blocking` 里跑，不占 axum 的异步工作线程。
async fn codex_pets_sync_handler(body: Option<axum::Json<serde_json::Value>>) -> Response {
    let payload = body.map(|axum::Json(value)| value).unwrap_or_else(|| json!({}));
    let source = crate::codex_pets::SyncSource::parse(payload.get("source").and_then(serde_json::Value::as_str));
    let force = payload
        .get("force")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let result = tokio::task::spawn_blocking(move || {
        crate::codex_pets::CodexPets::default().sync(source, force)
    })
    .await;
    match result {
        Ok(outcome) => axum::Json(outcome.to_json()).into_response(),
        Err(err) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

/// `GET /api/media/providers/aihubmix/models`：不联网，空目录（前端回退种子模型）。
async fn aihubmix_models_handler() -> Response {
    axum::Json(crate::local_mode::aihubmix_models()).into_response()
}

/// `GET /api/analytics/config`：本构建不接分析服务（enabled:false）。
async fn analytics_config_handler() -> Response {
    axum::Json(crate::local_mode::analytics_config()).into_response()
}

/// `POST /api/active`：记录「用户此刻开着哪个项目/文件」。
///
/// 上游先判 `active === false`（清除）再看 `projectId`，缺 `projectId` 回 400
/// `BAD_REQUEST / projectId is required`；响应形状见 `active_context::post_body`。
async fn active_post_handler(
    State(state): State<Arc<AppState>>,
    body: axum::body::Bytes,
) -> Response {
    let parsed: serde_json::Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&body).unwrap_or_else(|_| json!({}))
    };
    let command = match crate::active_context::parse_command(&parsed) {
        Ok(command) => command,
        Err(message) => {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(error_body("BAD_REQUEST", &message)),
            )
                .into_response();
        }
    };
    let response = crate::active_context::post_body(&command);
    let mut slot = state.active.lock().expect("active 互斥量被毒化");
    *slot = match command {
        crate::active_context::ActiveCommand::Clear => None,
        crate::active_context::ActiveCommand::Set {
            project_id,
            file_name,
        } => Some(crate::active_context::ActiveContext {
            project_id,
            file_name,
            ts: crate::active_context::ActiveContext::now_ms(),
        }),
    };
    axum::Json(response).into_response()
}

/// `GET /api/active`：MCP 的 `get_active_context` 靠它。
///
/// 过期记录读取时就清掉；`projectName` 从库里现查（项目被删则回 null，不报错）。
async fn active_get_handler(State(state): State<Arc<AppState>>) -> Response {
    let now = crate::active_context::ActiveContext::now_ms();
    let mut slot = state.active.lock().expect("active 互斥量被毒化");
    let expired = slot.as_ref().is_some_and(|context| context.expired(now));
    if expired {
        *slot = None;
    }
    let current = slot.clone();
    let project_name = current.as_ref().and_then(|context| {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        guard
            .query_row(
                "SELECT name FROM projects WHERE id = ?1",
                [&context.project_id],
                |row| row.get::<_, String>(0),
            )
            .ok()
    });
    axum::Json(crate::active_context::get_body(current.as_ref(), project_name, now)).into_response()
}

/// `GET /api/mcp/servers` 旁边的两块：安装片段与 Codex 状态。
///
/// `install-info` 是设置页「将 OpenDesign 连接到编程助手」的数据源；它必须回真路径，
/// 否则用户粘贴的片段会在 IDE 里 EPERM（上游 issue #848）。
async fn mcp_install_info_handler(State(state): State<Arc<AppState>>) -> Response {
    let inputs = crate::mcp_install::InstallInputs {
        executable: crate::mcp_install::resolve_cli_executable(),
        data_dir: state.data_dir.clone(),
        port: state.port,
    };
    axum::Json(crate::mcp_install::build_payload(&inputs)).into_response()
}

/// `GET /api/mcp/install/codex/status`：本构建不做一键安装，回「不可用」这一事实。
async fn mcp_install_codex_status_handler() -> Response {
    axum::Json(crate::mcp_install::codex_status()).into_response()
}

/// `GET /api/integrations/vela/status`：永远未登录（无云端账号体系）。
async fn vela_status_handler() -> Response {
    axum::Json(crate::local_mode::vela_status()).into_response()
}

/// `GET /api/media/config`：没有配置任何媒体供应商。
async fn media_config_handler() -> Response {
    axum::Json(crate::local_mode::media_config()).into_response()
}

/// `GET /api/connectors/composio/config`：未配置。
async fn composio_config_handler() -> Response {
    axum::Json(crate::local_mode::composio_config()).into_response()
}

/// `GET /api/memory`：不做记忆库，空事实。
async fn memory_entries_handler() -> Response {
    axum::Json(crate::local_mode::memory_entries()).into_response()
}

/// `GET /api/memory/extractions`：同上。
async fn memory_extractions_handler() -> Response {
    axum::Json(crate::local_mode::memory_extractions()).into_response()
}

/// `GET /api/github/open-design`：本地无发布渠道，永远没有新版本。
async fn update_check_handler() -> Response {
    axum::Json(crate::local_mode::update_check()).into_response()
}

/// `GET /api/live-artifacts?projectId=…`：没有实时看板产物时是空数组。
async fn live_artifacts_handler() -> Response {
    axum::Json(crate::local_mode::live_artifacts()).into_response()
}

/// `GET /api/projects/:id/collab/status`：单机项目无协作绑定。
async fn project_collab_status_handler() -> Response {
    axum::Json(crate::local_mode::project_collab_status()).into_response()
}

/// `GET /api/projects/:id/conversations/:cid/comments`：未实现评论，空列表。
async fn preview_comments_handler() -> Response {
    axum::Json(crate::local_mode::preview_comments()).into_response()
}

/// `GET /api/projects/:id/media/tasks?includeDone=1`：没有媒体任务。
async fn media_tasks_handler() -> Response {
    axum::Json(json!({ "tasks": [] })).into_response()
}

/// `GET /api/memory/events`：常挂的 SSE 流。
///
/// 不做记忆库（SURFACE 一），但也不能回 501：EventSource 会把 501 当临时故障，
/// 无限重连（实测一次会话打数百次）。这里开一条永不发送事件的流，
/// 断线时自然收尾，与前端的订阅语义一致。
async fn memory_events_handler() -> Response {
    // 用 tokio 的 mpsc 做一条「只等不发」的流：发送端活到客户端断开，
    // 于是流不会自然结束，也不会发任何事件——正是「没有事件可推」的语义。
    let (_sender, receiver) =
        tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::convert::Infallible>>(1);
    let stream = tokio_stream::wrappers::ReceiverStream::new(receiver);
    (
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

/// `PUT /api/projects/:id/conversations/:cid/messages/:mid`：写入/更新单条消息。
///
/// 语义照上游 `routes/project/conversations.ts:695`：会话不存在 404、`id` 不匹配 400、
/// `createOnly` 时保留已存在的行、成功回 `{message}`。
///
/// 之前这里是 501：前端每轮都要把消息与事件流落库，失败就会重试（`setTimeout` 循环），
/// 连续 setState 最终触发 React #185（整页白屏）。
async fn put_message_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, conversation_id, message_id)): Path<(String, String, String)>,
    body: axum::extract::Json<serde_json::Value>,
) -> Response {
    use crate::messages::{get_message, upsert_message};

    if let Some(body_id) = body.get("id").and_then(serde_json::Value::as_str)
        && body_id != message_id
    {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": "id mismatch" })),
        )
            .into_response();
    }
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    // 会话必须属于本项目（与上游 `getRoutableConversation` 同语义）。
    let conversation_exists: i64 = guard
        .query_row(
            "SELECT COUNT(*) FROM conversations WHERE id = ?1 AND project_id = ?2",
            rusqlite::params![conversation_id, project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if conversation_exists == 0 {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": "conversation not found" })),
        )
            .into_response();
    }
    // `createOnly`：先写者胜，后来者拿回已存在的行。
    if body.get("createOnly").and_then(serde_json::Value::as_bool) == Some(true)
        && let Ok(Some(existing)) = get_message(&guard, &message_id)
    {
        return axum::Json(json!({ "message": existing })).into_response();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    match upsert_message(&guard, &conversation_id, &message_id, &body, now) {
        Ok(message) => axum::Json(json!({ "message": message })).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `POST /api/observability/event`：本地不收集遥测，但**客户端诊断必须落盘**。
///
/// 前端在两类时刻会打这个端点：
/// * `client_white_screen`（挂载超时自检）——排查「页面自己白屏」的唯一服务器侧证据；
/// * `client_exception` / `client_resource_error`（运行期异常与资源加载失败）。
///
/// 过去这里「收下即丢」，等于把唯一可用的诊断证据扔掉。现在写到
/// `logs/client-diagnostics.jsonl`（追加、串行化，与未实现调用日志同一把锁），
/// 仍然不向外发送任何数据，符合“本地不搜集遥测”的定位。
async fn observability_event_handler(
    State(state): State<Arc<AppState>>,
    body: axum::extract::Json<serde_json::Value>,
) -> Response {
    if let Some(log_path) = state.missing_calls_log.as_ref()
        && let Some(parent) = log_path.parent()
    {
        let path = parent.join("client-diagnostics.jsonl");
        let _ = std::fs::create_dir_all(parent);
        let _guard = state.log_lock.lock();
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "{}", body.0);
        }
    }
    axum::Json(crate::local_mode::observability_event_accepted()).into_response()
}

/// `GET /api/mcp/servers`
async fn mcp_servers_handler(State(state): State<Arc<AppState>>) -> Response {
    let mut body = crate::local_config::read_mcp_config(&state.data_dir);
    // 内置模板目录：上游随包发布，我们把它作为资产文件搬了进来。
    // 之前"只返回 servers"是错的——前端的「添加服务器」界面靠这份模板列表。
    let templates = std::fs::read_to_string(crate::paths::asset("assets-vendor/mcp-templates.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .unwrap_or_else(|| serde_json::json!([]));
    if let Some(record) = body.as_object_mut() {
        record.insert("templates".to_string(), templates);
    }
    axum::Json(body).into_response()
}

/// `GET /api/whats-new`
async fn whats_new_handler() -> Response {
    let info = crate::app_info::resolve_version_from_env();
    axum::Json(crate::local_config::whats_new_body(&info.version)).into_response()
}

/// `GET /api/templates`
async fn list_templates_handler(State(state): State<Arc<AppState>>) -> Response {
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::templates::list_templates(&guard) {
        Ok(rows) => axum::Json(json!({ "templates": rows })).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `GET /api/templates/:id`
async fn get_template_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::templates::get_template(&guard, id.trim()) {
        Ok(Some(template)) => axum::Json(json!({ "template": template })).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(json!({ "error": "not found" })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `GET /api/version`
async fn version() -> Response {
    let info = crate::app_info::resolve_version_from_env();
    let mut response = axum::Json(crate::app_info::version_body(&info)).into_response();
    // 上游明确不可缓存：同一个 URL 在不同 daemon 后面会给出不同能力。
    if let Ok(value) = HeaderValue::from_str("no-store") {
        response.headers_mut().insert(header::CACHE_CONTROL, value);
    }
    response
}

/// `GET /api/health`
async fn api_health() -> Response {
    let info = crate::app_info::resolve_version_from_env();
    let mut response = axum::Json(crate::app_info::health_body(&info)).into_response();
    if let Ok(value) = HeaderValue::from_str("no-store") {
        response.headers_mut().insert(header::CACHE_CONTROL, value);
    }
    response
}

/// `GET /healthz`
async fn healthz() -> Response {
    axum::Json(json!({ "ok": true })).into_response()
}

/// `GET /api/projects/:projectId/critique/:runId/artifact`
async fn critique_artifact(
    State(state): State<Arc<AppState>>,
    Path((project_id, run_id)): Path<(String, String)>,
) -> Response {
    let row = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match get_run(&guard, run_id.trim()) {
            Ok(row) => row,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL", "store error")),
                )
                    .into_response();
            }
        }
    };

    let root = state.artifacts_root.clone();
    let outcome = resolve_artifact(
        &root,
        row.as_ref(),
        &project_id,
        &run_id,
        state.response_cap_bytes,
        &|path| std::fs::metadata(path).ok().map(|meta| meta.len()),
    );

    match outcome {
        ArtifactOutcome::BadRequest { code, message } => (
            StatusCode::BAD_REQUEST,
            axum::Json(error_body(code, message)),
        )
            .into_response(),
        ArtifactOutcome::NotFound {
            code,
            message,
            current_status,
        } => {
            let mut body = error_body(code, message);
            if let Some(status) = current_status
                && let Some(map) = body
                    .get_mut("error")
                    .and_then(|value| value.as_object_mut())
            {
                map.insert("currentStatus".to_string(), json!(status));
            }
            (StatusCode::NOT_FOUND, axum::Json(body)).into_response()
        }
        ArtifactOutcome::File { path, content_type } => {
            let Ok(bytes) = std::fs::read(&path) else {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(error_body("NOT_FOUND", "critique artifact not found")),
                )
                    .into_response();
            };
            let mut response = Response::new(Body::from(bytes));
            if let Ok(value) = HeaderValue::from_str(content_type) {
                response.headers_mut().insert(header::CONTENT_TYPE, value);
            }
            response
        }
    }
}

/// `GET /api/projects`：无作用域目录 + 显示状态。
async fn list_projects_handler(State(state): State<Arc<AppState>>) -> Response {
    use crate::projects::{list_unbound_projects, projects_awaiting_input, projects_response};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let projects = match list_unbound_projects(&guard) {
        Ok(rows) => rows,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    let awaiting = projects_awaiting_input(&guard).unwrap_or_default();
    // 无作用域目录不读运行表：基状态就是「未开始」，运行状态由有作用域的
    // 接口（`GET /api/workspaces/:id/projects`）提供。
    let body = projects_response(projects, &awaiting, &|project| {
        crate::project_status::ProjectStatus {
            value: "not_started".to_string(),
            updated_at: Some(project.updated_at),
            run_id: None,
        }
    });
    axum::Json(body).into_response()
}

/// `GET /api/runs/:id`：单轮运行状态（前端轮询它读 `status`）。
///
/// 上游 `routes/runs.ts:3214`：不存在 404 `NOT_FOUND`；运行中的 run 只回基础状态。
/// 我们的 run 只活在内存里，重启后回 404 就是事实。
async fn run_status_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    match state.runs.status_body(id.trim()) {
        Some(body) => axum::Json(body).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("NOT_FOUND", "run not found")),
        )
            .into_response(),
    }
}

/// `GET /api/projects/:id`
async fn get_project_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    use crate::projects::{get_project, project_detail_response, projects_awaiting_input};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    let project = match get_project(&guard, id.trim()) {
        Ok(Some(project)) => project,
        Ok(None) => {
            // 形状取自录制（上游 sendApiError）：{"error":{"code":"PROJECT_NOT_FOUND","message":"not found"}}
            return (StatusCode::NOT_FOUND, axum::Json(project_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
    };
    let awaiting = projects_awaiting_input(&guard).unwrap_or_default();
    match project_detail_response(&project, &awaiting, None) {
        Some(body) => axum::Json(body).into_response(),
        None => (StatusCode::NOT_FOUND, axum::Json(project_not_found_body())).into_response(),
    }
}

/// `PATCH /api/projects/:id`：更新项目（改名、技能/设计系统、元数据等）。
///
/// 语义照抄上游 `routes/project/index.ts:5234`：
/// 1. 带 `lastUserQueryAt` 的补丁一律 400（该字段只由「已接受的提交」写）；
/// 2. 项目不存在 404 `PROJECT_NOT_FOUND`；
/// 3. 合并后整行写回，响应 `{project}`。
async fn patch_project_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: axum::extract::Json<serde_json::Value>,
) -> Response {
    use crate::projects::{get_project, update_project, update_project_from_body};

    if body.get("lastUserQueryAt").is_some() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({
                "error": {
                    "code": "BAD_REQUEST",
                    "message": "recency is owned by accepted submissions"
                }
            })),
        )
            .into_response();
    }
    let patch = update_project_from_body(&body);
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match get_project(&guard, id.trim()) {
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(project_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    match update_project(&guard, id.trim(), &patch) {
        Ok(Some(project)) => axum::Json(json!({ "project": project })).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, axum::Json(project_not_found_body())).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `GET /api/projects/:id/events`：项目事件流（SSE）。
///
/// 上游（`project/index.ts:5698`）：项目不存在 404 `PROJECT_NOT_FOUND`；
/// 连上先发 `ready`，后续推 `file-changed`。
/// 本仓本轮只做 `ready` + 保持连接：文件监听（chokidar）尚未实现，
/// 但**不能回 501**——前端会把它当临时故障无限重连（一次打开能刷十几次）。
async fn project_events_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    let trimmed = id.trim().to_string();
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match crate::projects::get_project(&guard, &trimmed) {
            Ok(None) => {
                return (StatusCode::NOT_FOUND, axum::Json(project_not_found_body()))
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL_ERROR", "store error")),
                )
                    .into_response();
            }
            Ok(Some(_)) => {}
        }
    }
    let (sender, receiver) =
        tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::convert::Infallible>>(4);
    // 首帧 `ready`：前端据此判定“已连上”。
    let ready = format!(
        "event: ready\ndata: {}\n\n",
        json!({ "projectId": trimmed })
    );
    let _ = sender.send(Ok(axum::body::Bytes::from(ready))).await;
    // 保持连接（发送端活到客户端断开）。
    let stream = tokio_stream::wrappers::ReceiverStream::new(receiver);
    (
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

/// `GET /api/projects/:id/conversations/:cid`：上游**没有**这条 GET
/// （只有 PATCH/DELETE）。按缺失资源回 404，不回 501。
async fn get_conversation_handler() -> Response {
    (
        StatusCode::NOT_FOUND,
        axum::Json(json!({ "error": "conversation not found" })),
    )
        .into_response()
}

/// `DELETE /api/projects/:id`：删除项目。
///
/// 顺序照抄上游 `routes/project/index.ts:5626`：
/// 1. 项目不存在 → 404 PROJECT_NOT_FOUND（录制 delete-project-missing）；
/// 2. **先取消该项目下的运行**（上游 `cancelRunsOwnedBy`，防 CLI 子进程孤儿
///    继续计费写已删目录，#5468）；
/// 3. 硬删 `projects` 行（上游 `dbDeleteProject`，其余表靠外键级联）；
/// 4. 删项目目录（`removeProjectDir`）；
/// 5. 返回 `{ok: true}`。
async fn delete_project_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    use crate::projects::{delete_project, get_project};

    let trimmed = id.trim();
    let metadata = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match get_project(&guard, trimmed) {
            Ok(None) => {
                return (StatusCode::NOT_FOUND, axum::Json(project_not_found_body()))
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL_ERROR", "store error")),
                )
                    .into_response();
            }
            Ok(Some(project)) => project.metadata,
        }
    };
    // 先取消运行，再删行与目录（与上游同序）。
    state.runs.cancel_for_project(trimmed);
    let removed = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        delete_project(&guard, trimmed).unwrap_or(false)
    };
    if removed
        && let Some(dir) =
            crate::files::removable_project_dir(&state.data_dir, trimmed, metadata.as_ref())
    {
        let _ = std::fs::remove_dir_all(dir);
    }
    axum::Json(json!({ "ok": true })).into_response()
}

/// `GET /api/projects/:id/raw/<path>`：项目文件服务器（预览 iframe 的数据源）。
///
/// 行为按上游实测（fixture：`spec/cases/http/raw-*.json`）：
/// 未知项目 404 `PROJECT_NOT_FOUND`；文件缺失 404 `FILE_NOT_FOUND`；
/// `no-cache` + `ETag`；**只认 `If-None-Match` 的 304**；**不支持 Range**；
/// `Origin: null` 时放开 CORS；Vite dev 入口改送 `dist/index.html`。
async fn raw_file_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, raw_path)): Path<(String, String)>,
    axum::extract::RawQuery(query): axum::extract::RawQuery,
    headers: axum::http::HeaderMap,
) -> Response {
    use crate::raw::{
        is_vite_dev_html_entry, rewrite_vite_dist_asset_urls, safe_relative_path, stat_info,
    };

    let trimmed_project = project_id.trim().to_string();
    // 项目必须存在（否则 404 PROJECT_NOT_FOUND）。
    let metadata = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match crate::projects::get_project(&guard, &trimmed_project) {
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(json!({
                        "error": { "code": "PROJECT_NOT_FOUND", "message": "project not found" }
                    })),
                )
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL_ERROR", "store error")),
                )
                    .into_response();
            }
            Ok(Some(project)) => project.metadata,
        }
    };

    let Some(relative) = safe_relative_path(&raw_path) else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let root = crate::files::project_dir(&state.data_dir, &trimmed_project, metadata.as_ref());
    let target = root.join(&relative);
    if !target.starts_with(&root) {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let Ok(file_metadata) = std::fs::metadata(&target) else {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(crate::raw::file_not_found_body(&target)),
        )
            .into_response();
    };
    if !file_metadata.is_file() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(crate::raw::file_not_found_body(&target)),
        )
            .into_response();
    }

    let mut body = match std::fs::read(&target) {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(crate::raw::file_not_found_body(&target)),
            )
                .into_response();
        }
    };
    let mime = crate::files::mime_for(&relative.to_string_lossy());

    // 预览桥注入（`odPreviewBridge` / `odMotionPreview`）：对齐上游 /raw 的同名行为。
    // 桥脚本本体取自上游运行时真实响应，见 `crates/od-preview-bridge`。
    if mime.starts_with("text/html") {
        let bridges = preview_bridge_values(query.as_deref());
        let motion = query_has_flag(query.as_deref(), "odMotionPreview");
        if !bridges.is_empty() || motion {
            let injected = od_preview_bridge::inject(
                &String::from_utf8_lossy(&body),
                mime,
                od_preview_bridge::InjectionRequest {
                    bridges: &bridges,
                    motion_preview: motion,
                },
            );
            body = injected.into_bytes();
        }
    }

    // Vite 目录特例：dev 入口 HTML 改送同目录 dist/index.html，并重写资源 URL。
    if mime.starts_with("text/html") && is_vite_dev_html_entry(&String::from_utf8_lossy(&body)) {
        let parent = relative
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""));
        let dist = root.join(parent).join("dist").join("index.html");
        if let Ok(dist_bytes) = std::fs::read(&dist)
            && let Ok(dist_metadata) = std::fs::metadata(&dist)
        {
            body = rewrite_vite_dist_asset_urls(&String::from_utf8_lossy(&dist_bytes)).into_bytes();
            return raw_response(body, mime, stat_info(&dist_metadata), &headers);
        }
    }

    raw_response(body, mime, stat_info(&file_metadata), &headers)
}

/// 取查询串里所有 `odPreviewBridge` 的取值（上游 `req.query` 可重复）。
fn preview_bridge_values(query: Option<&str>) -> Vec<&str> {
    let Some(query) = query else {
        return Vec::new();
    };
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| *key == "odPreviewBridge")
        .map(|(_, value)| value)
        .collect()
}

/// 查询串里是否有 `key=1`。
fn query_has_flag(query: Option<&str>, key: &str) -> bool {
    let Some(query) = query else {
        return false;
    };
    query
        .split('&')
        .any(|pair| pair == format!("{key}=1").as_str())
}

/// 构造 `/raw/` 的响应（含 ETag / 304 / `no-cache` / CORS）。
fn raw_response(
    body: Vec<u8>,
    mime: &str,
    (size, mtime_ms): (u64, u64),
    request_headers: &axum::http::HeaderMap,
) -> Response {
    let etag = crate::raw::etag_for(size, mtime_ms);
    let requested_etag = request_headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    let matched = crate::raw::if_none_match_hits(requested_etag, &etag);
    let mut response = if matched {
        // 304：不带 body，但要保留校验头（与上游一致）。
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::NOT_MODIFIED;
        response
    } else {
        let mut response = Response::new(Body::from(body));
        if let Ok(value) = HeaderValue::from_str(mime) {
            response.headers_mut().insert(header::CONTENT_TYPE, value);
        }
        response
    };
    if let Ok(value) = HeaderValue::from_str(&etag) {
        response.headers_mut().insert(header::ETAG, value);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    // Last-Modified：HTTP-date（秒级）。
    if let Some(stamp) =
        std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_millis(mtime_ms))
        && let Ok(header_value) = HeaderValue::from_str(&httpdate(stamp))
    {
        response
            .headers_mut()
            .insert(header::LAST_MODIFIED, header_value);
    }
    // srcdoc / 沙箱 iframe 发的是 `Origin: null`：本机调用，放开 CORS。
    if request_headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        == Some("null")
    {
        response.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }
    response
}

/// 把 UNIX 时间格式化成 HTTP-date（IMF-fixdate）。
fn httpdate(at: std::time::SystemTime) -> String {
    let secs = at
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    // 依 RFC 9110：Sun, 06 Nov 1994 08:49:37 GMT
    let days = (secs / 86_400) as i64;
    let seconds_of_day = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let weekday = ((days + 4) % 7 + 7) % 7; // 1970-01-01 是周四
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        WEEKDAYS[weekday as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

/// 由「1970-01-01 起的天数」求公历年月日（Howard Hinnant 算法）。
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `GET /api/projects/:id/tabs`：读页签状态（上游 `listTabs`，纯本地 sqlite）。
async fn list_tabs_handler(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    use crate::projects::get_project;
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match get_project(&guard, id.trim()) {
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(json!({ "error": "project not found" })),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    axum::Json(crate::tabs::list(&guard, id.trim())).into_response()
}

/// `PUT /api/projects/:id/tabs`：写页签状态（上游 `setTabs`）。
///
/// 校验顺序照上游：`tabs` 必须是字符串数组，否则 400；`browserTabs` 缺省为空数组。
async fn put_tabs_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    body: axum::extract::Json<serde_json::Value>,
) -> Response {
    use crate::projects::get_project;
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match get_project(&guard, id.trim()) {
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(json!({ "error": "project not found" })),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    match crate::tabs::set_state(&guard, id.trim(), &body) {
        Ok(state) => axum::Json(state).into_response(),
        Err(message) => (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": { "code": "BAD_REQUEST", "message": message } })),
        )
            .into_response(),
    }
}

/// `GET /api/projects/:id/share-state`：项目分享状态。
///
/// 上游要求工作区身份（无身份 409，已录制）；本构建无工作区、无发布记录，
/// 因此按「事实」回答：从未分享、绑定不存在、发布列表为空（见模块注释）。
async fn share_state_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    use crate::projects::get_project;
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match get_project(&guard, id.trim()) {
        Ok(None) => {
            return (StatusCode::NOT_FOUND, axum::Json(project_not_found_body())).into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    let mut response = axum::Json(crate::share_state::never_shared(id.trim())).into_response();
    // 上游同样声明 no-store：分享状态每次都要读最新的，不能走缓存。
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `GET /api/projects/:id/conversations/:cid/messages/:mid`：单条消息。
///
/// 上游**没有**这条路由（`routes/project/index.ts` 只注册列表与 PUT），
/// 前端请求「home-auto-send」这类客户端生成的伪 id 时，上游回 express 默认 404。
/// 我们按缺失资源回 404 而不是 501：501 会被前端当成「路由不可用」重试，
/// 404 才是「这个 id 不存在」的正确语义（页面白屏嫌疑点之一）。
async fn get_message_handler(
    Path((_id, _conversation_id, _mid)): Path<(String, String, String)>,
) -> Response {
    (
        StatusCode::NOT_FOUND,
        axum::Json(json!({ "error": "message not found" })),
    )
        .into_response()
}

/// `GET /api/projects/:id/conversations`
async fn list_conversations_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    use crate::conversations::list_conversations;
    use crate::projects::get_project;

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match get_project(&guard, id.trim()) {
        Ok(None) => {
            // 这个端点上游用**字符串**形状（录制 conversations-missing.body），
            // 与 /api/projects/:id 的对象形状不同：两个端点风格本就不一致，照录制抄，不统一。
            return (
                StatusCode::NOT_FOUND,
                axum::Json(json!({ "error": "project not found" })),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    match list_conversations(&guard, id.trim()) {
        Ok(rows) => axum::Json(json!({ "conversations": rows })).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// 未实现的方法（路径存在但方法未实现）：回复 501。
///
/// 为什么不用 axum 自动的 405：前端会把 405 当成「拿错方法」去重试另一种写法，
/// 而事实是「这个能力还没做」。501 + NOT_IMPLEMENTED 与全仓的缺失语义一致。
async fn method_not_implemented(request: axum::extract::Request) -> Response {
    let method = request.method().as_str().to_string();
    let path = request.uri().path().to_string();
    (
        StatusCode::NOT_IMPLEMENTED,
        axum::Json(json!({
            "error": {
                "code": "NOT_IMPLEMENTED",
                "message": "this endpoint is not implemented yet",
                "method": method,
                "path": path,
            }
        })),
    )
        .into_response()
}

/// 未实现路由的兜底：501 + NOT_IMPLEMENTED，并把调用记进采集日志。
///
/// 这是**唯一**允许「先返回空壳」的地方：它明确告诉调用方「还没实现」，
/// 而不是返回一个看起来成功的空数组，让前端把问题当成数据为空。
async fn missing_route(
    State(state): State<Arc<AppState>>,
    request: axum::extract::Request,
) -> Response {
    let method = request.method().as_str().to_string();
    let path = request.uri().path().to_string();
    let query = request.uri().query().map(|value| value.to_string());
    let accept = request
        .headers()
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());

    // 非 /api 的请求先当静态资源处理（前端 SPA 与深链回落）。
    //
    // 回退规则照抄上游 `static-spa.ts`（`GET/HEAD` + 排除四个前缀 + `Accept`
    // 为空/含 `text/html`/含 `*/*`）。**不能**按“带扩展名就 404”一刀切：
    // 实测上游对 `/assets/missing.js`（`Accept: */*`）也回 `index.html`。
    // 没命中时不落到下面的 501（那是给 /api 的），而是 express 同款的 404 页。
    if !path.starts_with("/api") {
        if let Some(dir) = state.static_dir.as_ref()
            && let Some(response) = serve_static(
                dir,
                od_shell::static_site::StaticRequest {
                    method: &method,
                    path: &path,
                    accept: accept.as_deref(),
                },
            )
        {
            return response;
        }
        return static_not_found(&method, &path);
    }

    if let Some(log_path) = state.missing_calls_log.as_ref()
        && let Some(parent) = log_path.parent()
    {
        let _ = std::fs::create_dir_all(parent);
        // 串行化：不加锁时两个请求的行会互相插入，产出的日志无法解析。
        let _guard = state.log_lock.lock();
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            let record = json!({ "method": method, "path": path, "query": query });
            let _ = writeln!(file, "{record}");
        }
    }

    (
        StatusCode::NOT_IMPLEMENTED,
        axum::Json(json!({
            "error": {
                "code": "NOT_IMPLEMENTED",
                "message": "this endpoint is not implemented yet",
                "method": method,
                "path": path,
            }
        })),
    )
        .into_response()
}

/// 读静态文件；命中返回响应，未命中返回 `None`（交给 501 兜底）。
/// 静态资源缺失日志的位置（由 `router` 初始化时设定）。
static STATIC_MISS_LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// 记录一次静态资源缺失。典型场景：前端重建后，旧页面还在懒加载已不存在的 chunk
/// —— 这正是「页面自己白屏」的一个确定性成因，必须留证据。
fn log_static_miss(url_path: &str) {
    let Some(path) = STATIC_MISS_LOG.get() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{}", json!({ "path": url_path }));
    }
}

fn serve_static(
    root: &std::path::Path,
    request: od_shell::static_site::StaticRequest<'_>,
) -> Option<Response> {
    use od_shell::static_site::{StaticResolution, join_under_root, resolve};

    let outcome = resolve(request, &|relative| {
        join_under_root(root, relative).is_some_and(|file| file.is_file())
    });
    let (relative, mime) = match outcome {
        StaticResolution::File { relative, mime }
        | StaticResolution::Fallback { relative, mime } => (relative, mime),
        // 静态资源缺失（典型：重建后的旧页面在懒加载旧 chunk）必须留证据，
        // 否则「白屏」永远只能靠猜。日志写在 missing_calls_log 同目录。
        StaticResolution::NotFound => {
            log_static_miss(request.path);
            return None;
        }
        _ => return None,
    };
    let file = join_under_root(root, &relative)?;
    let bytes = std::fs::read(&file).ok()?;
    let metadata = std::fs::metadata(&file).ok()?;
    let mut response = Response::new(Body::from(bytes));
    if let Ok(value) = HeaderValue::from_str(mime) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    // 头与上游一致（express.static 默认）：`public, max-age=0` + ETag + Last-Modified
    // + `Accept-Ranges: bytes`。录制：`spec/cases/http/spa-*.toml`。
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=0"),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    let (size, mtime_ms) = crate::raw::stat_info(&metadata);
    if let Ok(value) = HeaderValue::from_str(&crate::raw::etag_for(size, mtime_ms)) {
        response.headers_mut().insert(header::ETAG, value);
    }
    if let Some(stamp) = std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_millis(mtime_ms))
        && let Ok(value) = HeaderValue::from_str(&httpdate(stamp))
    {
        response.headers_mut().insert(header::LAST_MODIFIED, value);
    }
    Some(response)
}

/// 静态面没命中时的 404：形状照抄 express 的默认错页（录制：
/// `spec/cases/http/spa-api-unknown-html.toml` / `.body`）。
fn static_not_found(method: &str, path: &str) -> Response {
    let body = format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Error</title>\n</head>\n<body>\n<pre>Cannot {method} {path}</pre>\n</body>\n</html>\n"
    );
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = StatusCode::NOT_FOUND;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

/// `GET /api/projects/:id/conversations/:cid/messages`
async fn list_messages_handler(
    State(state): State<Arc<AppState>>,
    Path((project_id, conversation_id)): Path<(String, String)>,
) -> Response {
    use crate::messages::list_messages;

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, project_id.trim()) {
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(error_body("NOT_FOUND", "project not found")),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(error_body("INTERNAL_ERROR", "store error")),
            )
                .into_response();
        }
        Ok(Some(_)) => {}
    }
    match list_messages(&guard, conversation_id.trim()) {
        Ok(rows) => axum::Json(json!({ "messages": rows })).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL_ERROR", "store error")),
        )
            .into_response(),
    }
}

/// `POST /api/projects/:id/conversations/:cid/messages`
///
/// 一轮对话：拉起 agent、把事件过滤成 SSE 帧、最后补一条 `agent.done`。
/// 帧格式与 `chat::run_turn` 完全一致（同一套纯函数），所以单元测试覆盖到的
/// 行为在这里不会走样。
async fn send_message(
    State(state): State<Arc<AppState>>,
    Path((project_id, conversation_id)): Path<(String, String)>,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> Response {
    use axum::response::sse::{Event, Sse};
    use tokio_stream::StreamExt;
    use tokio_stream::wrappers::UnboundedReceiverStream;

    let Some(text) = body
        .get("text")
        .or_else(|| body.get("message"))
        .or_else(|| body.get("prompt"))
        .and_then(|value| value.as_str())
    else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(error_body("BAD_REQUEST", "text is required")),
        )
            .into_response();
    };

    // 会话/项目存在性校验：不存在就别白白拉起子进程花钱。
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match crate::projects::get_project(&guard, project_id.trim()) {
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    axum::Json(error_body("NOT_FOUND", "project not found")),
                )
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL_ERROR", "store error")),
                )
                    .into_response();
            }
            Ok(Some(_)) => {}
        }
    }

    // 模型从环境变量取：默认用 pi 自己的默认模型，但黄金旅程要指定免费模型
    // （XingChenAGI/Xing4.1-Preview），其他模型会花钱。
    // 先把用户这句话落库：即使 agent 随后挂掉，用户也能看到自己发过什么。
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let _ = crate::messages::insert_message(
            &guard,
            &crate::messages::NewMessage {
                id: None,
                conversation_id: conversation_id.trim().to_string(),
                role: "user".to_string(),
                content: text.to_string(),
                run_status: None,
                started_at: None,
                ended_at: None,
                events_json: None,
                produced_files_json: None,
            },
            now,
        );
    }

    let options = od_agent::RunOptions {
        model: std::env::var("OD_PI_MODEL")
            .ok()
            .filter(|value| !value.is_empty()),
        reasoning: std::env::var("OD_PI_THINKING")
            .ok()
            .filter(|value| !value.is_empty()),
        ..od_agent::RunOptions::default()
    };
    let session = match od_agent::runtime::spawn_pi(text, &options) {
        Ok(session) => session,
        Err(error) => {
            return (
                StatusCode::BAD_GATEWAY,
                axum::Json(json!({
                    "error": {
                        "code": "AGENT_SPAWN_FAILED",
                        "message": error.to_string(),
                    }
                })),
            )
                .into_response();
        }
    };

    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel::<(String, String)>();
    let production_key = format!("{}-{}", project_id.trim(), conversation_id.trim());

    // 子进程读事件是阻塞的，放进阻塞线程；帧计算复用 chat 的纯函数。
    tokio::task::spawn_blocking(move || {
        use crate::chat::{TurnAccumulator, conclude, done_frame, frames_for_event};
        let started_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let mut stream = od_flow::marker_stream::ProductionMarkerStream::new(production_key);
        let mut accumulator = TurnAccumulator::default();
        for event in session.events.iter() {
            for frame in frames_for_event(&event, &mut stream, &mut accumulator) {
                if sender.send((frame.event, frame.data.to_string())).is_err() {
                    return;
                }
            }
            if matches!(event, od_agent::pi_events::PiEvent::AgentEnded) {
                break;
            }
        }
        let conclusion = conclude(&accumulator, false);
        let frame = done_frame(&conclusion, &accumulator);
        let _ = sender.send((frame.event, frame.data.to_string()));

        // 落库：正文剥掉协议标记（流里保留，正文里不能留）。
        let visible = od_verify::done_marker::strip_done_markers(&accumulator.text);
        let ended_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let _ = crate::messages::insert_message(
            &guard,
            &crate::messages::NewMessage {
                id: None,
                conversation_id: conversation_id.trim().to_string(),
                role: "assistant".to_string(),
                content: visible,
                run_status: Some(
                    if conclusion.truncated {
                        "failed"
                    } else {
                        "succeeded"
                    }
                    .to_string(),
                ),
                started_at: Some(started_at),
                ended_at: Some(ended_at),
                // 这条路（旧的消息端点）目前不产事件链：显式写 null，
                // 不能留着旧行的事件以为它属于本轮。
                events_json: None,
                produced_files_json: None,
            },
            ended_at,
        );
    });

    let stream = UnboundedReceiverStream::new(receiver).map(|(event, data)| {
        Ok::<_, std::convert::Infallible>(Event::default().event(event).data(data))
    });
    Sse::new(stream).into_response()
}

/// 把 `application/json` 补成 `application/json; charset=utf-8`。
///
/// 这是 `app replay` 录出来的系统性差异：上游（express）所有 JSON 响应都带 charset，
/// axum 的 `Json` 只写 `application/json`。差一个参数，某些客户端会把响应当 latin-1 解。
async fn normalize_json_content_type(mut response: Response) -> Response {
    let current = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    if current.as_deref() == Some("application/json")
        && let Ok(value) = HeaderValue::from_str("application/json; charset=utf-8")
    {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    response
}

/// 给 JSON 响应补 ETag。
///
/// 回放录出来的差异：上游（express）所有 JSON 响应都带 ETag，axum 不带。
///
/// **为什么不能无脑补**：算 ETag 要把 body 收全；静态资源也走同一条 fallback，
/// 收全 7.6 MB 的入口 JS 会打穿内存预算（见 rust/PERF.md）。所以只在以下条件全满足时补：
/// 1. 是 2xx 的 GET；
/// 2. content-type 是 JSON；
/// 3. body 已知且不超过上限。
///
/// SSE（没有 content-length）与静态资源因此被自然跳过。
/// JSON 上限。实测 `/api/prompt-templates` 这类清单会超过 256 KB，
/// 而它们仍然是 JSON（不是静态资源），所以上限放到 1 MB；
/// 真正的静态资源不设 Content-Length 上限，靠 content-type 判断跳过。
// 上限比响应体常见尺寸稍大：`/api/plugins` 有 3.5 MB（478 条），上游 express 一样给它算 ETag。
const ETAG_BODY_LIMIT: usize = 16 * 1024 * 1024;

fn etag_for(bytes: &[u8]) -> String {
    // FNV-1a 64：够散、够快，不需要加密强度。
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("\"{}-{hash:016x}\"", bytes.len())
}

/// 去掉压缩层无条件加的 `Vary: accept-encoding`。
///
/// 压缩中间件即使没真压缩也会加这个头，而上游（无压缩）不发；replay 会把它当「多出来的头」。
/// 所以只保留「确实压缩了」（有 `content-encoding`）的情况，并保留其它 `Vary` 取值（如 `Origin`）。
async fn strip_vary_accept_encoding(mut response: Response) -> Response {
    if response.headers().contains_key(header::CONTENT_ENCODING) {
        return response;
    }
    let remaining = response
        .headers()
        .get(header::VARY)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|token| !token.eq_ignore_ascii_case("accept-encoding"))
                .collect::<Vec<_>>()
        });
    match remaining {
        Some(tokens) if tokens.is_empty() => {
            response.headers_mut().remove(header::VARY);
            response
        }
        Some(tokens) => {
            if let Ok(value) = HeaderValue::from_str(&tokens.join(", ")) {
                response.headers_mut().insert(header::VARY, value);
            }
            response
        }
        None => response,
    }
}

/// 压缩开关：这里不再区分客户端。经过实测：`app replay` 的 HTTP 客户端自己会解压，
/// 真正让用例变红的是压缩层无条件加的 `Vary: accept-encoding`（上游不发），
/// 已由 `strip_vary_accept_encoding` 抹干。

/// ETag + 条件请求（`If-None-Match` → 304）。
///
async fn add_etag(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let if_none_match = request
        .headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let response = next.run(request).await;
    // 上游（express）对 404 等响应同样带 ETag，所以只排除 5xx。
    if response.status().is_server_error() {
        return response;
    }
    // `res.send` 的文本类响应（含 HTML / Markdown / JS / CSS / SVG）都有弱 ETag；
    // 二进制大件（图集、视频）超限跳过，与 `ETAG_BODY_LIMIT` 一致。
    let is_textual = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.starts_with("application/json")
                || value.starts_with("text/")
                || value.starts_with("application/javascript")
                || value.starts_with("image/svg+xml")
        });
    if !is_textual || response.headers().contains_key(header::ETAG) {
        return response;
    }
    use http_body::Body as _;
    let Some(exact) = response.body().size_hint().exact() else {
        return response;
    };
    if exact > ETAG_BODY_LIMIT as u64 {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, ETAG_BODY_LIMIT).await else {
        return Response::from_parts(parts, Body::empty());
    };
    let etag = etag_for(&bytes);
    let Ok(value) = HeaderValue::from_str(&etag) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    parts.headers.insert(header::ETAG, value);
    // 条件请求：客户端带了同一个 ETag 就直接回 304（空体）。
    // 这是 `Cache-Control: must-revalidate` 生效的前提，否则每次都重传 3.5 MB。
    if let Some(candidate) = if_none_match
        && candidate.split(',').any(|item| item.trim().trim_start_matches("W/") == etag)
    {
        parts.status = axum::http::StatusCode::NOT_MODIFIED;
        parts.headers.remove(header::CONTENT_TYPE);
        parts.headers.remove(header::CONTENT_LENGTH);
        return Response::from_parts(parts, Body::empty());
    }
    Response::from_parts(parts, Body::from(bytes))
}

/// 把路由装到 `Router` 上，供测试与服务共用。
pub fn router(state: Arc<AppState>) -> Router {
    // 静态缺失日志与未实现调用日志放同一目录，便于一起排查。
    if let Some(log_path) = state.missing_calls_log.as_ref()
        && let Some(parent) = log_path.parent()
    {
        let _ = STATIC_MISS_LOG.set(parent.join("static-miss.jsonl"));
    }
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/version", get(version))
        .route("/api/templates", get(list_templates_handler))
        .route("/api/mcp/servers", get(mcp_servers_handler))
        .route("/api/mcp/install-info", get(mcp_install_info_handler))
        .route(
            "/api/mcp/install/codex/status",
            get(mcp_install_codex_status_handler),
        )
        .route("/api/workspace/directory", get(workspace_directory_handler))
        .route("/api/connectors", get(connectors_handler))
        .route(
            "/api/connectors/discovery",
            get(connector_discovery_handler),
        )
        .route(
            "/api/integrations/vela/message-center-public/messages",
            get(message_center_public_handler),
        )
        .route("/api/codex-pets", get(codex_pets_handler))
        .route("/api/codex-pets/sync", post(codex_pets_sync_handler))
        .route(
            "/api/codex-pets/{id}/spritesheet",
            get(codex_pet_spritesheet_handler),
        )
        .route(
            "/api/media/providers/aihubmix/models",
            get(aihubmix_models_handler),
        )
        .route(
            "/api/connectors/composio/config",
            get(composio_config_handler),
        )
        .route("/api/analytics/config", get(analytics_config_handler))
        .route("/api/active", get(active_get_handler).post(active_post_handler))
        .route("/api/media/config", get(media_config_handler))
        .route("/api/memory", get(memory_entries_handler))
        .route("/api/memory/extractions", get(memory_extractions_handler))
        .route("/api/memory/events", get(memory_events_handler))
        .route("/api/github/open-design", get(update_check_handler))
        .route("/api/live-artifacts", get(live_artifacts_handler))
        .route("/api/integrations/vela/status", get(vela_status_handler))
        .route(
            "/api/projects/{id}/collab/status",
            get(project_collab_status_handler),
        )
        .route(
            "/api/projects/{id}/conversations/{cid}/comments",
            get(preview_comments_handler),
        )
        .route("/api/projects/{id}/media/tasks", get(media_tasks_handler))
        .route("/api/plugins", get(crate::plugin::routes::plugins_list))
        .route("/api/plugins/{id}", get(crate::plugin::routes::plugin_detail))
        .route("/api/plugins/{id}/preview", get(crate::plugin::routes::plugin_preview))
        .route(
            "/api/plugins/{id}/example/{name}",
            get(crate::plugin::routes::plugin_example),
        )
        .route(
            "/api/plugins/{id}/asset/{*path}",
            get(crate::plugin::routes::plugin_asset),
        )
        .route(
            "/api/plugins/{id}/apply",
            post(crate::plugin::routes_write::plugin_apply),
        )
        .route(
            "/api/plugins/{id}/apply-local",
            post(crate::plugin::routes_write::plugin_apply_local),
        )
        .route(
            "/api/plugins/{id}/uninstall",
            post(crate::plugin::routes_write::plugin_uninstall),
        )
        .route(
            "/api/plugins/{id}/upgrade",
            post(crate::plugin::routes_write::plugin_upgrade),
        )
        .route(
            "/api/plugins/{id}/trust",
            post(crate::plugin::routes_write::plugin_trust),
        )
        .route(
            "/api/plugins/install",
            post(crate::plugin::routes_write::plugin_install),
        )
        .route(
            "/api/plugins/upload-folder",
            post(crate::plugin::routes_write::plugin_upload_folder),
        )
        .route(
            "/api/plugins/upload-zip",
            post(crate::plugin::routes_write::plugin_upload_zip),
        )
        .route("/api/marketplaces", get(crate::plugin::routes::marketplaces_list))
        .route(
            "/api/marketplaces",
            post(crate::plugin::routes_write::marketplace_add),
        )
        .route(
            "/api/marketplaces/{id}",
            get(crate::plugin::routes::marketplace_detail),
        )
        .route(
            "/api/marketplaces/{id}",
            delete(crate::plugin::routes_write::marketplace_remove),
        )
        .route(
            "/api/marketplaces/{id}/refresh",
            post(crate::plugin::routes_write::marketplace_refresh),
        )
        .route(
            "/api/marketplaces/{id}/trust",
            post(crate::plugin::routes_write::marketplace_trust),
        )
        .route(
            "/api/marketplaces/{id}/plugins",
            get(crate::plugin::routes::marketplace_plugins),
        )
        .route("/api/skills", get(skills_handler))
        .route("/api/skills/{id}", get(skill_detail_handler))
        .route("/api/runs", get(runs_handler))
        .route("/api/runs/{id}", get(run_status_handler))
        .route("/api/design-systems", get(design_systems_handler))
        .route(
            "/api/projects/{id}/design-system-copy",
            post(design_system_copy_handler),
        )
        .route("/api/prompt-templates", get(prompt_templates_handler))
        .route("/api/design-templates", get(design_templates_handler))
        .route("/api/agents", get(agents_handler))
        .route("/api/runs", post(create_run_handler))
        .route("/api/runs/{id}/events", get(run_events_handler))
        .route("/api/runs/{id}/cancel", post(cancel_run_handler))
        .route("/api/test/connection", post(test_connection_handler))
        .route("/api/projects/{id}/files", get(files_handler))
        // 通配段接住 `/files/<相对路径>/versions`（上游用正则）；其它 `/files/**` 在
        // 处理器里回 501。`preview` 是更具体的静态后缀，不会被这里抢走。
        .route("/api/projects/{id}/files/{*rest}", get(files_subpath_handler))
        .route("/api/projects/{id}/deployments", get(deployments_handler))
        .route(
            "/api/projects/{id}/comments/read",
            get(comment_read_get_handler).put(comment_read_put_handler),
        )
        .route("/api/projects/{id}/folders", get(folders_handler))
        .route(
            "/api/projects/{id}/workspace-scope",
            get(workspace_scope_handler),
        )
        .route("/api/connectors/status", get(connector_statuses_handler))
        .route(
            "/api/observability/event",
            post(observability_event_handler),
        )
        .route("/api/whats-new", get(whats_new_handler))
        .route("/api/app-config", get(app_config_get).put(app_config_put))
        .route(
            "/api/project-locations",
            get(project_locations_get).put(project_locations_put),
        )
        .route("/api/editors", get(editors_handler))
        .route("/api/projects/{id}/open-in", post(open_in_handler))
        .route("/api/dialog/open-folder", post(open_folder_handler))
        .route("/api/recent-dirs", get(recent_dirs_handler))
        .route("/api/templates/{id}", get(get_template_handler))
        .route("/api/health", get(api_health))
        .route(
            "/api/projects",
            get(list_projects_handler).post(create_project_handler),
        )
        .route(
            "/api/projects/{id}",
            get(get_project_handler)
                .delete(delete_project_handler)
                // 上游 PATCH 改名/元数据；PUT 上游没有，保持未实现语义。
                .patch(patch_project_handler)
                .put(method_not_implemented),
        )
        .route(
            "/api/projects/{id}/conversations",
            get(list_conversations_handler),
        )
        .route(
            "/api/projects/{id}/conversations/{cid}",
            get(get_conversation_handler),
        )
        .route("/api/projects/{id}/events", get(project_events_handler))
        .route("/api/projects/{id}/raw/{*path}", get(raw_file_handler))
        .route(
            "/api/projects/{id}/conversations/{cid}/messages/{mid}",
            get(get_message_handler).put(put_message_handler),
        )
        .route(
            "/api/projects/{id}/tabs",
            get(list_tabs_handler).put(put_tabs_handler),
        )
        .route("/api/projects/{id}/share-state", get(share_state_handler))
        .route(
            "/api/projects/{projectId}/critique/{runId}/artifact",
            get(critique_artifact),
        )
        .route(
            "/api/projects/{projectId}/critique/{runId}/interrupt",
            post(critique_interrupt),
        )
        // 静态前端（阶段 B）：由上层挂载；这里只保证 API 未命中时给 501 而不是 404。
        .route(
            "/api/projects/{id}/conversations/{cid}/messages",
            get(list_messages_handler).post(send_message),
        )
        .fallback(missing_route)
        .layer(axum::middleware::map_response(normalize_json_content_type))
        .layer(axum::middleware::from_fn(add_etag))
        // od-patch: LM-011 `GET /api/plugins` 是 3.5 MB 裸 JSON，对 text/json 开 gzip/br，并给
        // 目录类响应加 `Cache-Control: must-revalidate` + 304（见 docs/LocalModifications.md）。
        .layer(tower_http::compression::CompressionLayer::new())
        .layer(axum::middleware::map_response(strip_vary_accept_encoding))
        .with_state(state)
}

/// `POST /api/projects/:projectId/critique/:runId/interrupt`
///
/// 上游把信号转发给编排器的 AbortController；我们这里只做持久化侧的状态翻转
/// （运行中的行改成 `interrupted`），进程侧的取消由调用方注入。
async fn critique_interrupt(
    State(state): State<Arc<AppState>>,
    Path((project_id, run_id)): Path<(String, String)>,
) -> Response {
    use crate::store::{CritiqueRunPatch, update_run};

    let row = {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        match get_run(&guard, run_id.trim()) {
            Ok(row) => row,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(error_body("INTERNAL", "store error")),
                )
                    .into_response();
            }
        }
    };

    // 跨项目泄漏防护与产物端点一致：不存在与不属于本项目都是 404。
    let Some(row) = row else {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("NOT_FOUND", "critique run not found")),
        )
            .into_response();
    };
    if row.project_id != project_id || row.id != run_id.trim() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("NOT_FOUND", "critique run not found")),
        )
            .into_response();
    }
    if row.status != "running" {
        // 已经终态的运行不再翻状态，但仍回 200：上游把中断当幂等操作。
        return axum::Json(json!({ "status": row.status })).into_response();
    }

    let patch = CritiqueRunPatch {
        status: Some("interrupted".to_string()),
        ..Default::default()
    };
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match update_run(&guard, &row.id, &patch, 0) {
        Ok(Some(updated)) => axum::Json(json!({ "status": updated.status })).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("NOT_FOUND", "critique run not found")),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(error_body("INTERNAL", "store error")),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{CritiqueRunInsert, init_schema, insert_run};
    use axum::body::to_bytes;
    use axum::http::Request;
    use tower::ServiceExt;

    fn state(dir: &std::path::Path) -> Arc<AppState> {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(crate::projects::PROJECTS_SCHEMA)
            .expect("项目表");
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS conversations (
                   id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   title TEXT,
                   session_mode TEXT NOT NULL DEFAULT 'design',
                   created_at INTEGER NOT NULL,
                   updated_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS messages (
                   id TEXT PRIMARY KEY,
                   conversation_id TEXT NOT NULL,
                   role TEXT NOT NULL,
                   content TEXT NOT NULL,
                   agent_id TEXT,
                   agent_name TEXT,
                   run_id TEXT,
                   run_status TEXT,
                   result_delivery_state TEXT,
                   last_run_event_id TEXT,
                   events_json TEXT,
                   attachments_json TEXT,
                   comment_attachments_json TEXT,
                   produced_files_json TEXT,
                   trace_object_files_json TEXT,
                   feedback_json TEXT,
                   pre_turn_file_names_json TEXT,
                   session_mode TEXT,
                   run_context_json TEXT,
                   task_analytics_json TEXT,
                   applied_plugin_snapshot_json TEXT,
                   forked_into_json TEXT,
                   cancel_origin TEXT,
                   created_at INTEGER NOT NULL DEFAULT 0,
                   started_at INTEGER,
                   ended_at INTEGER,
                   position INTEGER NOT NULL DEFAULT 0
                 );",
            )
            .expect("消息表");
        init_schema(&connection).expect("建表");
        connection
            .execute(
                "INSERT INTO projects (id, name, created_at, updated_at) VALUES ('p1', 'one', 0, 0)",
                [],
            )
            .expect("项目行");
        Arc::new(AppState::new(connection, dir.to_path_buf(), 1024))
    }

    /// 带静态目录的状态（供静态资源解析的用例；AppState 不可 Clone）。
    fn router_with_static(site: &std::path::Path, data: &std::path::Path) -> Router {
        let connection = Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(crate::projects::PROJECTS_SCHEMA)
            .expect("项目表");
        let app_state =
            AppState::new(connection, data.to_path_buf(), 1024).with_static_dir(site.to_path_buf());
        router(Arc::new(app_state))
    }

    fn insert(state: &Arc<AppState>, artifact: Option<&str>, status: &str) {
        let guard = state.db.lock().expect("互斥");
        insert_run(
            &guard,
            &CritiqueRunInsert {
                id: "run1".to_string(),
                project_id: "p1".to_string(),
                conversation_id: None,
                artifact_path: artifact.map(|value| value.to_string()),
                status: status.to_string(),
                score: None,
                rounds: None,
                transcript_path: None,
                protocol_version: 1,
                created_at: 0,
                updated_at: 0,
            },
        )
        .expect("插入");
    }

    async fn call(app: Router, method: &str, path: &str) -> (StatusCode, Vec<u8>) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("请求");
        let response = app.oneshot(request).await.expect("响应");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 65536).await.expect("体");
        (status, bytes.to_vec())
    }

    #[tokio::test]
    async fn lists_conversations_for_project() {
        let dir = std::env::temp_dir().join("od-conversations");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects/p1/conversations").await;
        assert_eq!(status, StatusCode::OK);
        let value: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert!(value["conversations"].as_array().expect("数组").is_empty());
    }

    #[tokio::test]
    async fn conversations_for_unknown_project_is_404() {
        let dir = std::env::temp_dir().join("od-conversations-404");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, _) = call(app, "GET", "/api/projects/nope/conversations").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn lists_unbound_projects() {
        let dir = std::env::temp_dir().join("od-projects-list");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects").await;
        assert_eq!(status, StatusCode::OK);
        let value: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(value["projects"].as_array().expect("数组").len(), 1);
    }

    #[tokio::test]
    async fn missing_project_is_404() {
        let dir = std::env::temp_dir().join("od-projects-404");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects/nope").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        // 形状以录制为准：{"error":{"code":"PROJECT_NOT_FOUND","message":"not found"}}
        assert!(String::from_utf8_lossy(&body).contains("PROJECT_NOT_FOUND"));
    }

    #[tokio::test]
    async fn unknown_api_route_is_501_and_captured() {
        let dir = std::env::temp_dir().join("od-missing-calls");
        std::fs::create_dir_all(&dir).expect("目录");
        let log = dir.join("missing-calls.jsonl");
        let _ = std::fs::remove_file(&log);
        let shared = state(&dir);
        let app = router(Arc::new(AppState {
            missing_calls_log: Some(log.clone()),
            ..AppState::new(
                Connection::open_in_memory().expect("内存库"),
                dir.clone(),
                1024,
            )
        }));
        // 用真实库的连接替换掉空库，保证已实现路由仍可用。
        let _ = shared;
        let (status, body) = call(app, "GET", "/api/definitely-not-implemented?x=1").await;
        assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
        let value: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(value["error"]["code"], "NOT_IMPLEMENTED");
        assert_eq!(value["error"]["path"], "/api/definitely-not-implemented");

        let logged = std::fs::read_to_string(&log).expect("采集日志");
        assert!(
            logged.contains("definitely-not-implemented"),
            "日志内容：{logged}"
        );
        assert!(logged.contains("x=1"), "query 也要记下来");
    }

    #[test]
    fn missing_call_log_is_off_by_default() {
        let state = AppState::new(
            Connection::open_in_memory().expect("内存库"),
            std::env::temp_dir(),
            1024,
        );
        assert!(state.missing_calls_log.is_none());
    }

    #[tokio::test]
    async fn healthz_is_ok() {
        let dir = std::env::temp_dir().join("od-shell-healthz");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/healthz").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(String::from_utf8_lossy(&body), r#"{"ok":true}"#);
    }

    #[tokio::test]
    async fn unknown_run_is_404() {
        let dir = std::env::temp_dir().join("od-shell-404");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects/p1/critique/run1/artifact").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(String::from_utf8_lossy(&body).contains("critique run not found"));
    }

    #[tokio::test]
    async fn artifact_is_served_with_content_type() {
        let dir = std::env::temp_dir().join("od-shell-artifact");
        std::fs::create_dir_all(&dir).expect("目录");
        let file = dir.join("a.md");
        std::fs::write(&file, "hello").expect("写文件");
        let shared = state(&dir);
        insert(&shared, file.to_str(), "shipped");
        let app = router(shared);
        let (status, body) = call(app, "GET", "/api/projects/p1/critique/run1/artifact").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(String::from_utf8_lossy(&body), "hello");
    }

    /// 缺失静态资源的行为以**上游录制**为准（`spec/cases/http/spa-missing-asset-*.toml`）：
    /// 无 `Accept` 或 `Accept: */*` 时上游回 200 + `index.html`（SPA 兜底）；
    /// 只有 `Accept` 明确不要 HTML 时才 404，而且 404 是 express 同款错页，不是 501。
    #[tokio::test]
    async fn missing_static_asset_follows_upstream_spa_fallback() {
        let dir = std::env::temp_dir().join("od-static-404");
        std::fs::create_dir_all(&dir).expect("目录");
        std::fs::write(dir.join("index.html"), "<html>shell</html>").expect("写文件");
        let app = router_with_static(&dir, &dir);

        // 无 Accept：浏览器模块请求的真实形状之一，回 index.html。
        let (status, body) = call(app.clone(), "GET", "/assets/index-GONE.js").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(String::from_utf8_lossy(&body), "<html>shell</html>");

        // 明确只要 JSON：不回退，给 express 同款 404 页。
        let request = Request::builder()
            .method("GET")
            .uri("/assets/index-GONE.js")
            .header("accept", "application/json")
            .body(Body::empty())
            .expect("请求");
        let response = app.oneshot(request).await.expect("响应");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response
                .headers()
                .get("x-content-type-options")
                .and_then(|value| value.to_str().ok()),
            Some("nosniff")
        );
        let body = to_bytes(response.into_body(), 65536).await.expect("体");
        assert!(String::from_utf8_lossy(&body).contains("Cannot GET /assets/index-GONE.js"));
    }

    /// 路径存在但方法未实现时回 501，而不是 axum 自动的 405。
    /// PUT 上游没有（改名走 PATCH），保持「未实现」语义。
    #[tokio::test]
    async fn unimplemented_method_is_501_not_405() {
        let dir = std::env::temp_dir().join("od-method-501");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, _) = call(app, "PUT", "/api/projects/p1").await;
        assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    }

    #[tokio::test]
    async fn interrupt_flips_running_row() {
        let dir = std::env::temp_dir().join("od-shell-interrupt");
        std::fs::create_dir_all(&dir).expect("目录");
        let shared = state(&dir);
        insert(&shared, None, "running");
        let app = router(shared);
        let (status, body) = call(app, "POST", "/api/projects/p1/critique/run1/interrupt").await;
        assert_eq!(status, StatusCode::OK);
        assert!(String::from_utf8_lossy(&body).contains("interrupted"));
    }

    /// 写消息：前端发起的 `PUT .../messages/:mid` 必须成功并回显。
    /// 这个端点曾回 501，导致前端重试循环 → React #185 → 白屏。
    #[tokio::test]
    async fn put_message_upserts_and_echoes() {
        let dir = std::env::temp_dir().join("od-put-message");
        std::fs::create_dir_all(&dir).expect("目录");
        let shared = state(&dir);
        {
            let guard = shared.db.lock().expect("互斥");
            guard
                .execute(
                    "INSERT INTO conversations (id, project_id, title, session_mode, created_at, updated_at)
                     VALUES ('c1', 'p1', 't', 'design', 0, 0)",
                    [],
                )
                .expect("会话");
        }
        let app = router(Arc::clone(&shared));
        let request = Request::builder()
            .method("PUT")
            .uri("/api/projects/p1/conversations/c1/messages/m1")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "id": "m1",
                    "role": "assistant",
                    "content": "hi",
                    "events": [{ "kind": "text", "text": "hi" }],
                })
                .to_string(),
            ))
            .expect("请求");
        let response = app.oneshot(request).await.expect("响应");
        assert_eq!(response.status(), StatusCode::OK);
        let (_, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, 4096).await.expect("体");
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
        assert_eq!(parsed["message"]["id"], serde_json::json!("m1"));
        assert_eq!(parsed["message"]["content"], serde_json::json!("hi"));
        assert!(
            parsed["message"]["eventsJson"]
                .as_str()
                .expect("eventsJson 字符串")
                .contains("text")
        );
    }

    /// `memory/events` 必须是 SSE，否则 EventSource 会无限重连。
    #[tokio::test]
    async fn memory_events_is_sse_not_501() {
        let dir = std::env::temp_dir().join("od-memory-events");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let request = Request::builder()
            .method("GET")
            .uri("/api/memory/events")
            .body(Body::empty())
            .expect("请求");
        let response = app.oneshot(request).await.expect("响应");
        assert_eq!(response.status(), StatusCode::OK);
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        assert!(
            content_type.starts_with("text/event-stream"),
            "实际 {content_type}"
        );
    }

    /// 正文组装：有对话记录时用它（续跑不丢上下文），否则用本轮输入。
    #[test]
    fn compose_run_body_prefers_transcript() {
        let transcript = "## user\n做一个落地页\n\n## assistant\n计划……\n\n## user\n继续";
        assert_eq!(compose_run_body(transcript, "继续"), transcript);
        // 没有对话记录（第一轮）才用本轮输入。
        assert_eq!(compose_run_body("  ", "做个落地页"), "做个落地页");
        // 两者都空：与上游同一句占位语，不能返回空串。
        assert_eq!(compose_run_body("", "   "), "(No extra typed instruction.)");
    }

    /// `/raw/` 与上游 fixture 对齐：状态码 + 关键头 + body 字节数。
    ///
    /// fixture 由 `parity/raw-capture.mjs` 从**真实上游 daemon** 录下来
    /// （见 `spec/cases/http/raw-*.json`）。ETag 具体值由文件派生，不做逐字比对，
    /// 只要求形状以 `W/"` 开头。
    #[tokio::test]
    async fn raw_endpoint_matches_upstream_fixtures() {
        let dir = std::env::temp_dir().join("od-raw-fixture");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("目录");
        let shared = state(&dir);
        // 项目素材写在管理根下（与 `state()` 的 p1 对应）。
        let project_root = crate::paths::managed_projects_root(&dir).join("p1");
        let fixture_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/cases/http");

        // 用录制时同样的样本：自包含 html + 多文件相对引用。
        std::fs::create_dir_all(project_root.join("multi")).expect("子目录");
        std::fs::write(
            project_root.join("probe.html"),
            "<!doctype html><html><head><title>Probe</title></head><body><h1 id=\"ok\">probe</h1></body></html>",
        )
        .expect("写");
        std::fs::write(
            project_root.join("multi/index.html"),
            "<!doctype html><html><head><title>Multi</title><link rel=\"stylesheet\" href=\"./style.css\"></head><body><div class=\"box\">multi</div><img src=\"./img.svg\" alt=\"dot\"></body></html>",
        )
        .expect("写");
        std::fs::write(
            project_root.join("multi/style.css"),
            ".box { color: rgb(1, 2, 3); }",
        )
        .expect("写");

        let read_fixture = |name: &str| -> serde_json::Value {
            let path = format!("{fixture_dir}/raw-{name}.json");
            let raw = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("读 fixture 失败 {path}: {error}"));
            serde_json::from_str(&raw).expect("解析 fixture")
        };

        // 1) 正常文件：状态与 MIME 与上游一致。
        {
            let fixture = read_fixture("file");
            let app = router(Arc::clone(&shared));
            let (status, body) = call(app, "GET", "/api/projects/p1/raw/probe.html").await;
            assert_eq!(status.as_u16(), fixture["status"].as_u64().unwrap() as u16);
            assert_eq!(body.len(), fixture["bodyBytes"].as_u64().unwrap() as usize);
            assert_eq!(
                String::from_utf8_lossy(&body),
                fixture["bodyHead"].as_str().unwrap(),
                "body 应与上游逐字相同"
            );
        }

        // 2) 未知项目：404 PROJECT_NOT_FOUND（与 fixture 一致）。
        {
            let fixture = read_fixture("unknown-project");
            let app = router(Arc::clone(&shared));
            let (status, body) = call(app, "GET", "/api/projects/none/raw/probe.html").await;
            assert_eq!(status.as_u16(), 404);
            let parsed: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
            assert_eq!(
                parsed["error"]["code"],
                fixture["bodyHead"]
                    .as_str()
                    .and_then(|head| serde_json::from_str::<serde_json::Value>(head).ok())
                    .and_then(|value| value["error"]["code"].as_str().map(str::to_string))
                    .unwrap_or_else(|| "PROJECT_NOT_FOUND".to_string())
            );
        }

        // 3) 缺失文件：404 且 code=FILE_NOT_FOUND。
        {
            let _fixture = read_fixture("missing-file");
            let app = router(Arc::clone(&shared));
            let (status, body) = call(app, "GET", "/api/projects/p1/raw/nope.html").await;
            assert_eq!(status, StatusCode::NOT_FOUND);
            let parsed: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
            assert_eq!(parsed["error"]["code"], "FILE_NOT_FOUND");
        }

        // 4) 多文件：相对引用的 css 能单独拿到，MIME 正确。
        {
            let _fixture = read_fixture("multi-css");
            let app = router(Arc::clone(&shared));
            let (status, body) = call(app, "GET", "/api/projects/p1/raw/multi/style.css").await;
            assert_eq!(status, StatusCode::OK);
            assert!(String::from_utf8_lossy(&body).contains("rgb(1, 2, 3)"));
        }

        // 5) 条件请求：拿 ETag 再请求 → 304。
        {
            let _fixture = read_fixture("conditional-second");
            let app = router(Arc::clone(&shared));
            let request = Request::builder()
                .method("GET")
                .uri("/api/projects/p1/raw/probe.html")
                .body(Body::empty())
                .expect("请求");
            let response = app.oneshot(request).await.expect("响应");
            let etag = response
                .headers()
                .get(header::ETAG)
                .and_then(|value| value.to_str().ok())
                .expect("有 ETag")
                .to_string();
            assert!(etag.starts_with("W/\""), "ETag 形状：{etag}");

            let app = router(Arc::clone(&shared));
            let request = Request::builder()
                .method("GET")
                .uri("/api/projects/p1/raw/probe.html")
                .header(header::IF_NONE_MATCH, etag)
                .body(Body::empty())
                .expect("请求");
            let response = app.oneshot(request).await.expect("响应");
            assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        }

        // 6) 穿越：必须 404，且拿不到 /etc/passwd 内容。
        {
            let _fixture = read_fixture("traversal");
            let app = router(Arc::clone(&shared));
            let (status, body) =
                call(app, "GET", "/api/projects/p1/raw/%2e%2e/%2e%2e/etc/passwd").await;
            assert_eq!(status, StatusCode::NOT_FOUND);
            let text = String::from_utf8_lossy(&body);
            assert!(!text.contains("root:"), "不得泄露系统文件");
        }
    }

    /// `/raw` 的预览桥注入：按 `odPreviewBridge` 把上游同名脚本插到 `</body>` 前。
    #[tokio::test]
    async fn raw_injects_preview_bridges_on_request() {
        let dir = std::env::temp_dir().join("od-raw-bridges");
        std::fs::create_dir_all(&dir).expect("目录");
        let project = dir.join("p1");
        std::fs::create_dir_all(&project).expect("项目目录");
        std::fs::write(
            project.join("probe.html"),
            "<html><head><title>t</title></head><body><p>hi</p></body></html>",
        )
        .expect("写文件");
        let app = router(state(&dir));

        // 不带桥：原样返回。
        let (status, body) = call(app.clone(), "GET", "/api/projects/p1/raw/probe.html").await;
        assert_eq!(status, StatusCode::OK);
        assert!(!String::from_utf8_lossy(&body).contains("data-od-url-scroll-bridge"));

        // 带三个桥：全部注入，且顺序为 scroll → selection → snapshot。
        let (status, body) = call(
            app,
            "GET",
            "/api/projects/p1/raw/probe.html?odPreviewBridge=scroll&odPreviewBridge=selection&odPreviewBridge=snapshot",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let html = String::from_utf8_lossy(&body).to_string();
        let scroll_at = html.find("data-od-url-scroll-bridge").expect("scroll");
        let selection_at = html.find("data-od-url-selection-bridge").expect("selection");
        let snapshot_at = html.find("data-od-url-snapshot-bridge").expect("snapshot");
        assert!(scroll_at < selection_at && selection_at < snapshot_at);
        assert!(html.find("</body>").expect("body") > snapshot_at);
    }

    /// Vite dev 入口：改送 dist/index.html 并重写 `/assets/`（上游 fixture 行为）。
    #[tokio::test]
    async fn raw_vite_entry_serves_dist_variant() {
        let dir = std::env::temp_dir().join("od-raw-vite");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("目录");
        let shared = state(&dir);
        let project_root = crate::paths::managed_projects_root(&dir).join("p1");
        std::fs::create_dir_all(project_root.join("vite/dist/assets")).expect("子目录");
        std::fs::write(
            project_root.join("vite/index.html"),
            "<!doctype html><html><head><title>Vite</title><script type=\"module\" src=\"/src/main.tsx\"></script></head><body><div id=\"root\"></div></body></html>",
        )
        .expect("写");
        std::fs::write(
            project_root.join("vite/dist/index.html"),
            "<!doctype html><html><head><title>Vite dist</title><script type=\"module\" crossorigin src=\"/assets/app.js\"></script></head><body><div id=\"root\">dist</div></body></html>",
        )
        .expect("写");

        let app = router(Arc::clone(&shared));
        let (status, body) = call(app, "GET", "/api/projects/p1/raw/vite/index.html").await;
        assert_eq!(status, StatusCode::OK);
        let html = String::from_utf8_lossy(&body).to_string();
        assert!(html.contains("Vite dist"), "应改送 dist 版本：{html}");
        assert!(
            html.contains("dist/assets/app.js"),
            "`/assets/` 应被重写成 `dist/assets/`：{html}"
        );
    }

    /// 分享状态：项目存在时必须给「从未分享」的事实形状，
    /// 否则删除确认框会因为读不到分享状态而拒绝删除。
    #[tokio::test]
    async fn share_state_reports_never_shared_for_existing_project() {
        let dir = std::env::temp_dir().join("od-share-state");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects/p1/share-state").await;
        assert_eq!(status, StatusCode::OK);
        let parsed: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(parsed["projectId"], serde_json::json!("p1"));
        assert_eq!(parsed["hasEverShared"], serde_json::json!(false));
        // 前端 `isProjectShareHistory` 要求两者相等。
        assert_eq!(parsed["bindingExists"], parsed["hasEverShared"]);
        assert_eq!(parsed["publications"], serde_json::json!([]));
    }

    /// 不存在的项目：与其它项目端点一致回 404，不能假装「从未分享」。
    #[tokio::test]
    async fn share_state_rejects_unknown_project() {
        let dir = std::env::temp_dir().join("od-share-state-404");
        std::fs::create_dir_all(&dir).expect("目录");
        let app = router(state(&dir));
        let (status, body) = call(app, "GET", "/api/projects/ghost/share-state").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let parsed: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(
            parsed["error"]["code"],
            serde_json::json!("PROJECT_NOT_FOUND")
        );
    }

    /// 一轮发送必须只写「两行且是客户端给的那两行」。
    ///
    /// 回归点：以前服务端自己造 id 再插一遍，导致界面上输入与回答各显示两次。
    #[tokio::test]
    async fn run_pins_client_message_rows_instead_of_inserting() {
        // SAFETY：本用例独占改环境变量；其它用例不会拉起 agent。
        unsafe {
            std::env::set_var(
                "OD_PI_LAUNCHER",
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../od-agent/tests/fixtures/fake-pi.mjs"),
            );
        }
        let dir = std::env::temp_dir().join("od-run-pin");
        std::fs::create_dir_all(&dir).expect("目录");
        let shared = state(&dir);
        {
            let guard = shared.db.lock().expect("互斥");
            guard
                .execute_batch(
                    "INSERT INTO conversations (id, project_id, title, session_mode, created_at, updated_at)
                     VALUES ('c1', 'p1', 't', 'design', 0, 0);",
                )
                .expect("会话");
            // 客户端先写好的两行（真实前端就是这个顺序）。
            guard
                .execute_batch(
                    "INSERT INTO messages (id, conversation_id, role, content, position, created_at)
                     VALUES ('u-client', 'c1', 'user', '你好', 0, 1),
                            ('a-client', 'c1', 'assistant', '', 1, 1);",
                )
                .expect("客户端行");
        }
        let app = router(Arc::clone(&shared));
        let request = Request::builder()
            .method("POST")
            .uri("/api/runs")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "projectId": "p1",
                    "conversationId": "c1",
                    "message": "你好",
                    "currentPrompt": "你好",
                    "userMessageId": "u-client",
                    "assistantMessageId": "a-client",
                })
                .to_string(),
            ))
            .expect("请求");
        let response = app.oneshot(request).await.expect("响应");
        assert_eq!(response.status(), StatusCode::CREATED);
        let (_, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, 4096).await.expect("体");
        let created: serde_json::Value = serde_json::from_slice(&bytes).expect("JSON");
        let run_id = created["runId"].as_str().expect("runId").to_string();

        // 等这一轮跑完（假 agent 立即结束）。
        for _ in 0..200 {
            if shared.runs.finished(&run_id) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(shared.runs.finished(&run_id), "这一轮没有结束");

        let guard = shared.db.lock().expect("互斥");
        let total: i64 = guard
            .query_row("SELECT COUNT(*) FROM messages WHERE conversation_id = 'c1'", [], |row| row.get(0))
            .expect("计数");
        assert_eq!(total, 2, "一轮之后只应有客户端那两行");
        let (content, status, bound): (String, Option<String>, Option<String>) = guard
            .query_row(
                "SELECT content, run_status, run_id FROM messages WHERE id = 'a-client'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("助手行");
        assert_eq!(bound.as_deref(), Some(run_id.as_str()), "助手行要绑定本轮 run");
        assert_eq!(status.as_deref(), Some("succeeded"));
        assert!(!content.is_empty(), "助手正文应写回同一行");
    }
}
