//! 编译期身份常量生成器。
//!
//! 读仓库根的 `project.config.toml`，生成 `OUT_DIR/identity.rs`，由 `src/identity.rs`
//! 用 `include!` 引入。这样 Rust 侧不再有任何硬编码的产品名 / MCP 名 / 默认端口。
//!
//! 为什么用构建脚本而不是运行时读文件：
//! 发布物里不该带一份可被随手改掉的身份配置——身份是**构建事实**，不是用户设置。
//! 改名流程见 `docs/Identity.md`。
//!
//! 失败时直接 panic：宁可构建失败，也不要静默用兜底值生成一个名字不对的包。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// 仓库根：`<root>/crates/od-server` 往上两级。
fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR 缺失"));
    manifest
        .parent()
        .and_then(Path::parent)
        .expect("无法从 CARGO_MANIFEST_DIR 推导仓库根")
        .to_path_buf()
}

/// 从表格里取一个字符串字段，缺失即失败。
fn string_field(table: &toml::Table, section: &str, key: &str) -> String {
    table
        .get(section)
        .and_then(|value| value.as_table())
        .and_then(|inner| inner.get(key))
        .and_then(|value| value.as_str())
        .unwrap_or_else(|| panic!("project.config.toml 缺少 {section}.{key}（或它不是字符串）"))
        .to_string()
}

/// 从表格里取一个整数字段，缺失即失败。
fn integer_field(table: &toml::Table, section: &str, key: &str) -> i64 {
    table
        .get(section)
        .and_then(|value| value.as_table())
        .and_then(|inner| inner.get(key))
        .and_then(|value| value.as_integer())
        .unwrap_or_else(|| panic!("project.config.toml 缺少 {section}.{key}（或它不是整数）"))
}

fn main() {
    let config_path = repo_root().join("project.config.toml");
    println!("cargo:rerun-if-changed={}", config_path.display());

    let text = fs::read_to_string(&config_path)
        .unwrap_or_else(|error| panic!("读不到 {}：{error}", config_path.display()));
    let table: toml::Table = text
        .parse()
        .unwrap_or_else(|error| panic!("{} 解析失败：{error}", config_path.display()));

    let product_name = string_field(&table, "product", "name");
    let product_version = string_field(&table, "product", "version");
    let cli_bin = string_field(&table, "cli", "bin");
    let mcp_server_name = string_field(&table, "mcp", "serverName");
    let resource_scheme = string_field(&table, "mcp", "resourceScheme");
    let default_data_dir = string_field(&table, "server", "dataDir");
    let default_project_root = string_field(&table, "server", "projectRoot");
    let default_port = integer_field(&table, "server", "port");
    assert!(
        (1..=65535).contains(&default_port),
        "project.config.toml 的 server.port 不是合法端口：{default_port}"
    );

    let generated = format!(
        "// 由 crates/od-server/build.rs 从 project.config.toml 生成，请勿手改。\n\
         pub const PRODUCT_NAME: &str = {product_name:?};\n\
         pub const PRODUCT_VERSION: &str = {product_version:?};\n\
         pub const CLI_BIN: &str = {cli_bin:?};\n\
         pub const MCP_SERVER_NAME: &str = {mcp_server_name:?};\n\
         pub const RESOURCE_SCHEME: &str = {resource_scheme:?};\n\
         pub const DEFAULT_PORT: u16 = {default_port};\n\
         pub const DEFAULT_DATA_DIR: &str = {default_data_dir:?};\n\
         pub const DEFAULT_PROJECT_ROOT: &str = {default_project_root:?};\n"
    );

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR 缺失"));
    fs::write(out_dir.join("identity.rs"), generated).expect("写入 identity.rs 失败");
}
