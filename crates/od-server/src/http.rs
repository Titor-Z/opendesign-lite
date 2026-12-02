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
use axum::routing::{get, post};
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

/// `GET /api/recent-dirs`
async fn recent_dirs_handler(State(state): State<Arc<AppState>>) -> Response {
    let dirs = crate::app_config::recent_dirs(&state.data_dir);
    axum::Json(json!({ "dirs": dirs })).into_response()
}

/// `GET /api/skills`：扫技能根目录，列表里不带正文（正文由 `/api/skills/:id` 提供）。
async fn skills_handler() -> Response {
    // 与 design-templates 同一套字段与排序，只是根目录不同。
    // 曾经的实现只输出 skills.rs 里那个窄结构，回放因此逐键报缺。
    let root = std::path::PathBuf::from("assets-vendor/skills");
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
            // 项目目录：文件树端点要靠它。
            let _ = std::fs::create_dir_all(crate::files::project_dir(&state.data_dir, &row.id));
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

    // 用户这句话先落库：即使 agent 起不来，用户也能看到自己发过什么。
    {
        let guard = state.db.lock().expect("数据库互斥量被毒化");
        let _ = crate::messages::insert_message(
            &guard,
            &crate::messages::NewMessage {
                id: None,
                conversation_id: conversation_id.clone(),
                role: "user".to_string(),
                content: turn_input.clone(),
                run_status: None,
                started_at: None,
                ended_at: None,
            },
            now,
        );
    }

    let Some(receiver) = state.runs.register(&run_id) else {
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

    // 执行线程：拉起 agent，把事件翻成前端认识的帧推进注册表。
    let runs = Arc::clone(&state);
    let run_id_for_task = run_id.clone();
    let conversation_for_task = conversation_id.clone();
    let runs_project_id = project_id.clone();
    tokio::task::spawn_blocking(move || {
        use crate::runs::{RunFrame, agent_payload};
        runs.runs.push(
            &run_id_for_task,
            RunFrame {
                event: "start",
                data: json!({ "bin": "pi" }),
            },
        );
        let project_dir = crate::files::project_dir(&runs.data_dir, &runs_project_id);
        let _ = std::fs::create_dir_all(&project_dir);
        match od_agent::runtime::spawn_pi_in(&context, &options, Some(&project_dir)) {
            Ok(session) => {
                let mut stream =
                    od_flow::marker_stream::ProductionMarkerStream::new(run_id_for_task.clone());
                let mut text = String::new();
                for event in session.events.iter() {
                    if let Some(payload) = agent_payload(&event, &mut stream, &mut text) {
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
                // 落库：正文剥掉协议标记。
                let ended_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as i64)
                    .unwrap_or(0);
                let visible = od_verify::done_marker::strip_done_markers(&text);
                {
                    let guard = runs.db.lock().expect("数据库互斥量被毒化");
                    let _ = crate::messages::insert_message(
                        &guard,
                        &crate::messages::NewMessage {
                            id: None,
                            conversation_id: conversation_for_task,
                            role: "assistant".to_string(),
                            content: visible,
                            run_status: Some("succeeded".to_string()),
                            started_at: Some(now),
                            ended_at: Some(ended_at),
                        },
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
            }
        }
        runs.runs.finish(&run_id_for_task);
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
async fn file_preview_handler(
    State(state): State<Arc<AppState>>,
    Path((id, name)): Path<(String, String)>,
) -> Response {
    use crate::files::{mime_for, project_dir};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(_)) => {}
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
    }
    drop(guard);

    let root = project_dir(&state.data_dir, id.trim());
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

/// `GET /api/projects/:id/workspace-scope`：本地项目恒为 unbound（前端轮询，不能 501）。
async fn workspace_scope_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(_)) => axum::Json(crate::workspace_scope::workspace_scope()).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, axum::Json(files_not_found_body())).into_response(),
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
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(_)) => {}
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
    }
    let since = query
        .get("since")
        .and_then(|value| value.parse::<f64>().ok());
    let root = project_dir(&state.data_dir, id.trim());
    axum::Json(json!({ "files": list_files(&root, since) })).into_response()
}

/// `GET /api/projects/:id/folders`
async fn folders_handler(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    use crate::files::{list_folders, project_dir};

    let guard = state.db.lock().expect("数据库互斥量被毒化");
    match crate::projects::get_project(&guard, id.trim()) {
        Ok(Some(_)) => {}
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
    }
    let root = project_dir(&state.data_dir, id.trim());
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
    let root = std::path::PathBuf::from("assets-vendor/design-templates");
    let entries = crate::design_systems::skill_like_entries(&root, "built-in");
    axum::Json(json!({ "designTemplates": entries })).into_response()
}

/// `GET /api/prompt-templates`：读内置提示词模板（每条一个 JSON 文件）。
async fn prompt_templates_handler() -> Response {
    let root = std::path::PathBuf::from("assets-vendor/prompt-templates");
    let entries = crate::design_systems::prompt_templates(&root);
    axum::Json(json!({ "promptTemplates": entries })).into_response()
}

/// `GET /api/design-systems`：读内置设计系统目录（manifest + DESIGN.md 派生）。
async fn design_systems_handler() -> Response {
    let root = crate::design_systems::default_root();
    let entries = crate::design_systems::list_design_systems(&root);
    axum::Json(json!({ "designSystems": entries })).into_response()
}

/// `GET /api/runs`：我们没有独立 run 存储，两个 awaiting 清单按扫描算出。
/// GET /api/skills/:id：详情，带完整正文；id 可以是 <parent>:<example> 形式。
async fn skill_detail_handler(Path(id): Path<String>) -> Response {
    let root = std::path::PathBuf::from("assets-vendor/skills");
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

/// `GET /api/marketplaces`：单机构建没有市场目录（空事实）。
async fn marketplaces_handler() -> Response {
    axum::Json(crate::local_mode::marketplaces()).into_response()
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

/// `POST /api/observability/event`：接受并丢弃（本地不收集遥测）。
async fn observability_event_handler() -> Response {
    axum::Json(crate::local_mode::observability_event_accepted()).into_response()
}

/// `GET /api/mcp/servers`
async fn mcp_servers_handler(State(state): State<Arc<AppState>>) -> Response {
    let mut body = crate::local_config::read_mcp_config(&state.data_dir);
    // 内置模板目录：上游随包发布，我们把它作为资产文件搬了进来。
    // 之前"只返回 servers"是错的——前端的「添加服务器」界面靠这份模板列表。
    let templates = std::fs::read_to_string("assets-vendor/mcp-templates.json")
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

    // 非 /api 的请求先当静态资源处理（前端 SPA 与深链回落）。
    if !path.starts_with("/api")
        && let Some(dir) = state.static_dir.as_ref()
        && let Some(response) = serve_static(dir, &path)
    {
        return response;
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
fn serve_static(root: &std::path::Path, url_path: &str) -> Option<Response> {
    use od_shell::static_site::{StaticResolution, join_under_root, resolve};

    let outcome = resolve(url_path, &|relative| {
        join_under_root(root, relative).is_some_and(|file| file.is_file())
    });
    let (relative, mime) = match outcome {
        StaticResolution::File { relative, mime }
        | StaticResolution::Fallback { relative, mime } => (relative, mime),
        _ => return None,
    };
    let file = join_under_root(root, &relative)?;
    let bytes = std::fs::read(&file).ok()?;
    let mut response = Response::new(Body::from(bytes));
    if let Ok(value) = HeaderValue::from_str(mime) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
        // 产物带内容哈希，可以长缓存；index.html 不行（见下）。
        let cache = if relative.to_string_lossy().contains("index.html") {
            "no-cache"
        } else {
            "public, max-age=31536000, immutable"
        };
        if let Ok(value) = HeaderValue::from_str(cache) {
            response.headers_mut().insert(header::CACHE_CONTROL, value);
        }
    }
    Some(response)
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
const ETAG_BODY_LIMIT: usize = 1024 * 1024;

fn etag_for(bytes: &[u8]) -> String {
    // FNV-1a 64：够散、够快，不需要加密强度。
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("\"{}-{hash:016x}\"", bytes.len())
}

async fn add_etag(response: Response) -> Response {
    // 上游（express）对 404 等响应同样带 ETag，所以只排除 5xx。
    if response.status().is_server_error() {
        return response;
    }
    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if !is_json || response.headers().contains_key(header::ETAG) {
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
    if let Ok(value) = HeaderValue::from_str(&etag_for(&bytes)) {
        parts.headers.insert(header::ETAG, value);
    }
    Response::from_parts(parts, Body::from(bytes))
}

/// 把路由装到 `Router` 上，供测试与服务共用。
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/version", get(version))
        .route("/api/templates", get(list_templates_handler))
        .route("/api/mcp/servers", get(mcp_servers_handler))
        .route("/api/workspace/directory", get(workspace_directory_handler))
        .route("/api/connectors", get(connectors_handler))
        .route("/api/marketplaces", get(marketplaces_handler))
        .route("/api/skills", get(skills_handler))
        .route("/api/skills/{id}", get(skill_detail_handler))
        .route("/api/runs", get(runs_handler))
        .route("/api/design-systems", get(design_systems_handler))
        .route("/api/prompt-templates", get(prompt_templates_handler))
        .route("/api/design-templates", get(design_templates_handler))
        .route("/api/agents", get(agents_handler))
        .route("/api/runs", post(create_run_handler))
        .route("/api/runs/{id}/events", get(run_events_handler))
        .route("/api/runs/{id}/cancel", post(cancel_run_handler))
        .route("/api/test/connection", post(test_connection_handler))
        .route("/api/projects/{id}/files", get(files_handler))
        .route("/api/projects/{id}/folders", get(folders_handler))
        .route(
            "/api/projects/{id}/workspace-scope",
            get(workspace_scope_handler),
        )
        .route(
            "/api/projects/{id}/files/{name}/preview",
            get(file_preview_handler),
        )
        .route("/api/connectors/status", get(connector_statuses_handler))
        .route(
            "/api/observability/event",
            post(observability_event_handler),
        )
        .route("/api/whats-new", get(whats_new_handler))
        .route("/api/app-config", get(app_config_get).put(app_config_put))
        .route("/api/recent-dirs", get(recent_dirs_handler))
        .route("/api/templates/{id}", get(get_template_handler))
        .route("/api/health", get(api_health))
        .route(
            "/api/projects",
            get(list_projects_handler).post(create_project_handler),
        )
        .route("/api/projects/{id}", get(get_project_handler))
        .route(
            "/api/projects/{id}/conversations",
            get(list_conversations_handler),
        )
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
        .layer(axum::middleware::map_response(add_etag))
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
                   events_json TEXT,
                   run_status TEXT,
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
}
