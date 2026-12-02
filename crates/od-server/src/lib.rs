//! 后端：HTTP/SSE 与 sqlite 访问（对应上游 daemon 的 HTTP 面）。
//!
//! 能力层归属与验收条目见 `rust/MAP.md` 与 `rust/ACCEPTANCE.md`。

pub mod app_config;
pub mod app_info;
pub mod artifact;
pub mod chat;
pub mod conversations;
pub mod design_systems;
pub mod files;
pub mod http;
pub mod local_config;
pub mod local_mode;
pub mod messages;
pub mod project_create;
pub mod project_status;
pub mod projects;
pub mod runs;
pub mod schema;
pub mod schema_init;
pub mod skills;
pub mod sse;
pub mod store;
pub mod templates;
pub mod workspace_scope;
