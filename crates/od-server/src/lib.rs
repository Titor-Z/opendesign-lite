//! 后端：HTTP/SSE 与 sqlite 访问（对应上游 daemon 的 HTTP 面）。
//!
//! 能力层归属与验收条目见 `rust/MAP.md` 与 `rust/ACCEPTANCE.md`。

pub mod app_config;
pub mod active_context;
pub mod app_info;
pub mod artifact;
pub mod chat;
pub mod codex_pets;
pub mod comments_read;
pub mod conversations;
pub mod daemon;
pub mod deployments;
pub mod design_system_copy;
pub mod design_systems;
pub mod file_versions;
pub mod files;
pub mod folder_dialog;
pub mod host_tools;
pub mod http;
pub mod identity;
pub mod local_config;
pub mod local_mode;
pub mod mcp;
pub mod mcp_install;
pub mod messages;
pub mod migrate_projects;
pub mod paths;
pub mod plugin;
pub mod project_create;
pub mod project_status;
pub mod projects;
pub mod raw;
pub mod runs;
pub mod run_pin;
pub mod schema;
pub mod schema_init;
pub mod share_state;
pub mod skills;
pub mod sse;
pub mod store;
pub mod system_prompt;
pub mod tabs;
pub mod templates;
pub mod turn_events;
pub mod workspace_scope;
