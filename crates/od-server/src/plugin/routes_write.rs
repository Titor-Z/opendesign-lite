//! 插件域的 HTTP 写面（安装/卸载/升级/信任/应用）与市场写面。

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::installer::InstallError;
use crate::http::AppState;

/// 安装/卸载类的错误 → 状态码 + 上游同款错误体。
fn install_error_response(error: InstallError) -> Response {
    let (status, code) = match &error {
        InstallError::UnsupportedSource(_) => (StatusCode::UNPROCESSABLE_ENTITY, "unsupported_source"),
        InstallError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "invalid_plugin"),
        InstallError::NotFound(_) => (StatusCode::NOT_FOUND, "plugin-not-found"),
        InstallError::Forbidden(_) => (StatusCode::FORBIDDEN, "plugin-not-removable"),
        InstallError::Io(_) => (StatusCode::INTERNAL_SERVER_ERROR, "io_error"),
    };
    (status, Json(json!({ "error": { "code": code, "message": error.message() } }))).into_response()
}

/// `POST /api/plugins/:id/uninstall`
pub async fn plugin_uninstall(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    if super::record::get_installed_plugin(&connection, &id).ok().flatten().is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "plugin not found" })),
        )
            .into_response();
    }
    match super::installer::uninstall(&connection, &state.data_dir, &id) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(error) => install_error_response(error),
    }
}

/// `POST /api/plugins/:id/upgrade`
pub async fn plugin_upgrade(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::installer::upgrade(&connection, &id) {
        Ok(record) => Json(json!({ "ok": true, "plugin": serde_json::to_value(record).unwrap_or(Value::Null) })).into_response(),
        Err(error) => install_error_response(error),
    }
}

/// `POST /api/plugins/:id/trust`：`{trust: 'trusted'|'restricted'}`
pub async fn plugin_trust(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<Value>>,
) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let Some(trust) = payload.get("trust").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "trust must be one of: trusted, restricted" })),
        )
            .into_response();
    };
    if trust != "trusted" && trust != "restricted" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "trust must be one of: trusted, restricted" })),
        )
            .into_response();
    }
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::installer::set_trust(&connection, &id, trust) {
        Ok(record) => Json(serde_json::to_value(record).unwrap_or(Value::Null)).into_response(),
        Err(error) => install_error_response(error),
    }
}

/// `POST /api/plugins/install`：`{source:'local-folder', path}` 或 `{entry:'open-design/<id>'}`。
pub async fn plugin_install(State(state): State<Arc<AppState>>, body: Option<Json<Value>>) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    let outcome = match payload.get("source").and_then(Value::as_str) {
        Some("local-folder") => {
            let Some(path) = payload.get("path").and_then(Value::as_str) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "path is required" })),
                )
                    .into_response();
            };
            super::installer::install_from_local_folder(&connection, &state.data_dir, std::path::Path::new(path))
        }
        // 目录条目：`entry` 是 `open-design/<id>` 或裸 id。
        Some("marketplace") | None if payload.get("entry").is_some() => {
            let entry = payload
                .get("entry")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            super::installer::install_from_bundled(&connection, &super::routes::bundled_root(), &entry)
        }
        Some(other) => Err(InstallError::UnsupportedSource(format!(
            "install source '{other}' is not supported yet"
        ))),
        None => Err(InstallError::Invalid("source is required".to_string())),
    };
    match outcome {
        Ok(record) => (
            StatusCode::CREATED,
            Json(serde_json::to_value(record).unwrap_or(Value::Null)),
        )
            .into_response(),
        Err(error) => install_error_response(error),
    }
}

/// `POST /api/plugins/upload-folder`：`{path}`
pub async fn plugin_upload_folder(
    State(state): State<Arc<AppState>>,
    body: Option<Json<Value>>,
) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let Some(path) = payload.get("path").and_then(Value::as_str) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "path is required" }))).into_response();
    };
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::installer::install_from_local_folder(&connection, &state.data_dir, std::path::Path::new(path)) {
        Ok(record) => (
            StatusCode::CREATED,
            Json(serde_json::to_value(record).unwrap_or(Value::Null)),
        )
            .into_response(),
        Err(error) => install_error_response(error),
    }
}

/// `POST /api/plugins/upload-zip`：本轮不解压，明确回 422。
pub async fn plugin_upload_zip() -> Response {
    install_error_response(InstallError::UnsupportedSource(
        "zip upload is not supported yet; unzip the plugin folder and use upload-folder".to_string(),
    ))
}

/// `POST /api/plugins/:id/apply` 与 `/apply-local`。
pub async fn plugin_apply(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<Value>>,
) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let inputs = payload.get("inputs").cloned().unwrap_or_else(|| json!({}));
    let locale = payload.get("locale").and_then(Value::as_str);
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    let Some(record) = super::record::get_installed_plugin(&connection, &id).ok().flatten() else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "plugin not found" })),
        )
            .into_response();
    };
    if super::record::is_internal_bundled_strategy_v2(&record) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "plugin not found" })),
        )
            .into_response();
    }
    match super::apply::apply_plugin(&connection, &record, &inputs, locale) {
        Ok(result) => Json(result.to_json()).into_response(),
        Err(missing) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "missing_inputs", "fields": missing.fields })),
        )
            .into_response(),
    }
}

/// `POST /api/plugins/:id/apply-local`：与 `apply` 同语义，多回一个标记头。
pub async fn plugin_apply_local(
    state: State<Arc<AppState>>,
    path: AxumPath<String>,
    body: Option<Json<Value>>,
) -> Response {
    let mut response = plugin_apply(state, path, body).await;
    response
        .headers_mut()
        .insert("x-od-plugin-apply-local", axum::http::HeaderValue::from_static("1"));
    response
}

/// `POST /api/marketplaces`：`{url, trust?}`
pub async fn marketplace_add(State(state): State<Arc<AppState>>, body: Option<Json<Value>>) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let Some(url) = payload.get("url").and_then(Value::as_str) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "url is required" }))).into_response();
    };
    let trust = match payload.get("trust").and_then(Value::as_str) {
        Some(value @ ("trusted" | "official")) => value,
        _ => "restricted",
    };
    // 只认 https；自家仓库 URL 会改写成配置基址（与上游 `resolveMarketplaceFetchUrl` 一致）。
    let resolved = match super::marketplaces::registry_id_from_url(url) {
        Some(id) => super::marketplaces::manifest_url_for_registry(&id),
        None => url.to_string(),
    };
    if !resolved.starts_with("https://") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "marketplace url must use https://" })),
        )
            .into_response();
    }
    let text = match fetch_text(&resolved) {
        Ok(text) => text,
        Err(message) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "error": {
                        "code": "marketplace-add-failed",
                        "message": format!("Fetch failed: {message}"),
                        "data": { "errors": [] }
                    }
                })),
            )
                .into_response();
        }
    };
    if serde_json::from_str::<Value>(&text)
        .ok()
        .filter(|value| value.get("name").is_some() && value.get("plugins").is_some())
        .is_none()
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": {
                    "code": "marketplace-add-failed",
                    "message": "marketplace manifest failed validation",
                    "data": { "errors": [] }
                }
            })),
        )
            .into_response();
    }
    let id = uuid::Uuid::new_v4().to_string();
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::marketplaces::upsert(&connection, &id, &resolved, trust, &text) {
        Ok(row) => (StatusCode::CREATED, Json(row.to_json())).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `POST /api/marketplaces/:id/refresh`
pub async fn marketplace_refresh(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    let existing = match super::marketplaces::get(&connection, &id) {
        Ok(Some(row)) => row,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "marketplace not found" })),
            )
                .into_response();
        }
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    // 种子市场优先读本地文件，避免联网也能刷新。
    let seeded = super::marketplaces::registry_file(&id);
    let text = if seeded.is_file() {
        std::fs::read_to_string(&seeded).unwrap_or_default()
    } else {
        match fetch_text(&existing.url) {
            Ok(text) => text,
            Err(message) => {
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(json!({ "error": { "code": "marketplace-refresh-failed", "message": format!("Fetch failed: {message}"), "data": { "errors": [] } } })),
                )
                    .into_response();
            }
        }
    };
    let text = super::marketplaces::normalize_manifest(&text);
    match super::marketplaces::upsert(&connection, &id, &existing.url, &existing.trust, &text) {
        Ok(row) => Json(row.to_json()).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `POST /api/marketplaces/:id/trust`
pub async fn marketplace_trust(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<Value>>,
) -> Response {
    let payload = body.map(|Json(value)| value).unwrap_or_else(|| json!({}));
    let Some(trust) = payload
        .get("trust")
        .and_then(Value::as_str)
        .filter(|value| matches!(*value, "trusted" | "restricted" | "official"))
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "trust must be one of: trusted, restricted, official" })),
        )
            .into_response();
    };
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::marketplaces::set_trust(&connection, &id, trust) {
        Ok(Some(row)) => Json(row.to_json()).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "marketplace not found" })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// `DELETE /api/marketplaces/:id`
pub async fn marketplace_remove(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let Ok(connection) = state.db.lock() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "db").into_response();
    };
    match super::marketplaces::remove(&connection, &id) {
        Ok(true) => Json(json!({ "ok": true })).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "marketplace not found" })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// 出网取文本（8 秒超时，与宠物同步同一套）。
fn fetch_text(url: &str) -> Result<String, String> {
    let response = ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .build()
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(code) => format!("{code}"),
            other => other.to_string(),
        })?;
    response
        .into_body()
        .read_to_string()
        .map_err(|error| error.to_string())
}
