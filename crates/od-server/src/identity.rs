//! 身份常量：产品名、CLI 名、MCP 名、默认端口与默认项目根。
//!
//! 这些值的**唯一来源**是仓库根的 `project.config.toml`，由 `build.rs` 在编译期生成；
//! 本文件只做引入与再导出，任何一处手写品牌字串都是 bug（`parity/check-identity.mjs` 会查）。
//!
//! 改名流程见 `docs/Identity.md`。

include!(concat!(env!("OUT_DIR"), "/identity.rs"));

/// 默认监听地址：只绑本机回环，单机构建不对外暴露。
pub const DEFAULT_HOST: &str = "127.0.0.1";

/// 拼出默认的本地服务地址，例如 `http://127.0.0.1:7456`。
/// MCP 安装片段与 `install-info` 的 `daemonUrl` 都用它，避免两处各自拼串。
pub fn local_base_url(port: u16) -> String {
    format!("http://{DEFAULT_HOST}:{port}")
}
