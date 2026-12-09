//! MCP 服务端（stdio），对应上游 `apps/daemon/src/mcp.ts`。
//!
//! 结构：
//! - `tools`：工具声明表（名字与描述与上游一致）；
//! - `exec`：把工具调用翻译成对本地守护进程的 HTTP 请求；
//! - `protocol`：JSON-RPC 2.0 over stdio（按行）。
//!
//! 与上游的差异（全部登记在 `docs/Extensions.md` EXT-005）：
//! 1. **无云账号工具**：`start_vela_login` / `get_vela_login_status` 不出现在 `tools/list`；
//! 2. **无工作区 scope 头**：单机构建没有工作区身份，请求一律 headerless；
//! 3. **无 MCP 观察上报**：上游会往 `/api/analytics/mcp/*` 打点，本构建不收集用户数据。

pub mod brief;
pub mod exec;
pub mod protocol;
pub mod tools;

pub use protocol::StdioSession;

/// 启动 stdio 服务：读完 stdin 即退出。
///
/// `daemon_url` 由命令行 `--daemon-url` 或 `--port` 推导，见 `main.rs`。
pub fn serve(daemon_url: &str) -> std::io::Result<()> {
    // 协议的 stdout 只能放 JSON，任何提示信息都必须走 stderr。
    eprintln!(
        "[mcp] {name} {version} → {daemon_url}",
        name = crate::identity::MCP_SERVER_NAME,
        version = crate::identity::PRODUCT_VERSION,
    );
    StdioSession::new(daemon_url.to_string()).run()
}
