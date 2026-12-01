//! HTTP 面：axum 路由与处理器。
//!
//! 只搬已经在矩阵里立住的端点；其余路由按域逐步加，覆盖率由
//! `parity/coverage.mjs` 计算（没有影子用例的路由一律不算实现）。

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
}

impl AppState {
    /// 新建状态。
    pub fn new(db: Connection, artifacts_root: PathBuf, response_cap_bytes: u64) -> Self {
        AppState {
            db: Mutex::new(db),
            artifacts_root,
            response_cap_bytes,
        }
    }
}

fn error_body(code: &str, message: &str) -> serde_json::Value {
    json!({ "error": { "code": code, "message": message } })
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
    };
    let awaiting = projects_awaiting_input(&guard).unwrap_or_default();
    match project_detail_response(&project, &awaiting, None) {
        Some(body) => axum::Json(body).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            axum::Json(error_body("NOT_FOUND", "project not found")),
        )
            .into_response(),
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

/// 把路由装到 `Router` 上，供测试与服务共用。
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/projects", get(list_projects_handler))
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
        assert!(String::from_utf8_lossy(&body).contains("project not found"));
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
