//! `GET /api/mcp/install-info`：给设置页生成「粘贴即用」的 MCP 安装片段。
//!
//! 与上游 `apps/daemon/src/mcp-install-info.ts` 的关系：
//! - **字段集合逐个对齐**（`command`/`args`/`env`/`daemonUrl`/`webBaseUrl`/`platform`/
//!   `cliExists`/`nodeExists`/`buildHint`），前端才能原样渲染；
//! - **值的语义变了**：上游 `command` 是 Node 运行时、`args[0]` 是 `dist/cli.js`；
//!   我们是原生可执行文件，`command` 就是它自己，`args[0]` 是 `mcp` 子命令。
//!   形状不变、语义按平台真实情况重写，登记在 `docs/Extensions.md` EXT-007。
//! - **`webBaseUrl` 恒等于 `daemonUrl`**：本构建前端与 API 同源（同一个端口），
//!   上游要等 `OD_WEB_PORT` 才知道；这里没有未知的情况。
//!
//! 服务端名（`opendesigner`）**不在 payload 里**——上游把键名写死在前端，我们同样
//! 交给前端常量（`__OD_MCP_SERVER_NAME__`），以保持与上游的契约字节一致。

use std::path::PathBuf;

use serde_json::{Value, json};

/// 生成 payload 需要的输入。全部来自运行时事实，便于单测构造。
pub struct InstallInputs {
    /// 当前可执行文件绝对路径（`std::env::current_exe`）。
    pub executable: Option<PathBuf>,
    /// 数据根目录（与守护进程一致，写进 `env` 让 MCP 进程读到同一份数据）。
    pub data_dir: PathBuf,
    /// 守护进程端口。
    pub port: u16,
}

/// 平台标识：与上游 `process.platform` 同名，前端据此选路径提示与快捷键。
fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    }
}

/// 构建 payload（纯函数，便于单测）。
pub fn build_payload(inputs: &InstallInputs) -> Value {
    let daemon_url = crate::identity::local_base_url(inputs.port);
    let executable_exists = inputs
        .executable
        .as_ref()
        .is_some_and(|path| path.exists());
    let command = inputs
        .executable
        .as_ref()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    // 数据目录必须显式传给被拉起的 MCP 进程：IDE 拉起的子进程不继承我们的环境，
    // 不传就会回落到相对路径（上游 issue #848 的同类故障）。
    let env = json!({ "OD_DATA_DIR": inputs.data_dir.to_string_lossy() });
    let args = json!(["mcp", "--daemon-url", daemon_url]);
    let hint = if executable_exists {
        Value::Null
    } else {
        json!(format!(
            "找不到 {bin} 可执行文件（{path}）。请重新构建：cargo build -p od-server，然后刷新此面板。",
            bin = crate::identity::CLI_BIN,
            path = command,
        ))
    };
    json!({
        "command": command,
        "args": args,
        "env": env,
        "daemonUrl": daemon_url,
        "webBaseUrl": daemon_url,
        "platform": platform(),
        // 上游用这两个字段让前端提示「Node 或 cli.js 缺失」；本构建是原生二进制，
        // 两者都表示「command 这个文件在不在」。
        "cliExists": executable_exists,
        "nodeExists": executable_exists,
        "buildHint": hint,
    })
}

/// `GET /api/mcp/install/codex/status`：本构建不做 Codex 一键安装。
///
/// 返回「事实」而不是 501：前端 `CodexInstallToggle` 拿到 200 后看到 `available:false`
/// 就不渲染按钮；501 会被它当成网络故障、并让面板顶部报错。
pub fn codex_status() -> Value {
    json!({ "available": false, "installed": false })
}

/// 安装片段里应该指向的可执行文件。
///
/// 桌面壳（`od-desktop`）是 **GUI 子系统**，不适合承载 stdio MCP；安装包里两者同在
/// 一个目录，所以优先用同目录的 `odr`，找不到才回退到当前进程（命令行模式）。
/// 这个优先级必须在服务端决定：前端拿到的 `command` 是直接写给 IDE 的。
pub fn resolve_cli_executable() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let directory = current.parent()?;
    let sibling = directory.join(format!(
        "{}{}",
        crate::identity::CLI_BIN,
        std::env::consts::EXE_SUFFIX
    ));
    if sibling.is_file() {
        return Some(sibling);
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 优先同目录的 `odr`，否则回退到当前进程（两种都是合法结果）。
    #[test]
    fn cli_executable_prefers_sibling_binary() {
        let resolved = resolve_cli_executable().expect("应能解析可执行文件");
        let name = resolved.file_name().expect("有文件名").to_string_lossy().to_string();
        let sibling = format!("{}{}", crate::identity::CLI_BIN, std::env::consts::EXE_SUFFIX);
        let current = std::env::current_exe().expect("current_exe");
        assert!(
            name == sibling || resolved == current,
            "既不是同目录 odr 也不是当前进程：{name}"
        );
    }

    /// 可执行文件存在时不给 buildHint，且 args 指向 `mcp` 子命令。
    #[test]
    fn payload_points_at_mcp_subcommand() {
        let executable = std::env::current_exe().expect("current_exe");
        let payload = build_payload(&InstallInputs {
            executable: Some(executable.clone()),
            data_dir: PathBuf::from("D:/opendesign-lite/data"),
            port: 7456,
        });
        assert_eq!(payload["args"][0], json!("mcp"));
        assert_eq!(payload["args"][1], json!("--daemon-url"));
        assert_eq!(payload["args"][2], json!("http://127.0.0.1:7456"));
        assert_eq!(payload["daemonUrl"], json!("http://127.0.0.1:7456"));
        assert_eq!(payload["webBaseUrl"], json!("http://127.0.0.1:7456"));
        assert_eq!(payload["cliExists"], json!(true));
        assert_eq!(payload["nodeExists"], json!(true));
        assert_eq!(payload["buildHint"], Value::Null);
        assert_eq!(payload["command"], json!(executable.to_string_lossy()));
        assert_eq!(payload["env"]["OD_DATA_DIR"], json!("D:/opendesign-lite/data"));
    }

    /// 可执行文件缺失时给本地口径的 buildHint（不出现上游的 pnpm 命令）。
    #[test]
    fn missing_binary_explains_local_build() {
        let payload = build_payload(&InstallInputs {
            executable: Some(PathBuf::from("D:/nope/odr.exe")),
            data_dir: PathBuf::from("data"),
            port: 7456,
        });
        assert_eq!(payload["cliExists"], json!(false));
        let hint = payload["buildHint"].as_str().unwrap();
        assert!(hint.contains("cargo build -p od-server"), "{hint}");
        assert!(!hint.contains("pnpm"), "{hint}");
    }

    /// 字段集合必须与上游一致（多一个少一个都会让前端渲染错位）。
    #[test]
    fn payload_has_upstream_field_set() {
        let payload = build_payload(&InstallInputs {
            executable: None,
            data_dir: PathBuf::from("data"),
            port: 7456,
        });
        let mut keys: Vec<&str> = payload
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "args",
                "buildHint",
                "cliExists",
                "command",
                "daemonUrl",
                "env",
                "nodeExists",
                "platform",
                "webBaseUrl",
            ]
        );
    }
}
