//! 本地服务入口：同源托管前端产物 + API，端口与上游一致（7456）。
//!
//! 用法：
//!   cargo run -p od-server -- [--port 7456] [--static web-vite/dist] [--data data]
//!   cargo run -p od-server -- mcp [--daemon-url http://127.0.0.1:7456]
//!
//! 二进制名、默认端口、默认数据目录都来自 `project.config.toml`（见 `docs/Identity.md`），
//! 本文件不写死任何身份字串。

use std::path::PathBuf;
use std::process::Command;

use od_server::identity::{DEFAULT_DATA_DIR, DEFAULT_PORT};
use od_server::daemon::DaemonConfig;

fn arg(name: &str, fallback: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|value| value == name)
        .and_then(|index| args.get(index + 1).cloned())
        .unwrap_or_else(|| fallback.to_string())
}

/// 应用根：从可执行文件往上找带 `project.config.toml` 的目录。
///
/// 为什么需要它：开发布局是 `target/<profile>/odr.exe`，而 `--static web-vite/dist`
/// 与 `--data data` 是**仓库根相对**的路径。若按当前工作目录解析，
/// 在 `target/release` 里双击 `odr.exe` 就会「静态产物不存在、只有 API 可用」。
/// 安装后的布局找不到该文件，就回落到当前目录（行为与以前一致）。
fn app_root() -> Option<PathBuf> {
    // 向上找带 `project.config.toml` 的目录；同样支持桌面壳注入的
    // `OD_ASSET_ROOT`（安装后根本没有该标记文件）。
    od_env::app_root(od_env::ROOT_MARKER)
}

/// 把相对路径解析成绝对路径：优先相对应用根，解析不了就相对当前目录。
fn resolve_path(value: &str, root: Option<&PathBuf>) -> PathBuf {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        return path;
    }
    match root {
        Some(root) => root.join(path),
        None => path,
    }
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 子命令分派：`odr mcp` 是 stdio MCP 服务端（被编程助手拉起），
    // 其余一律当伺服命令（`odr` / `odr --port N`）。
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("mcp") {
        return run_mcp(&argv[1..]);
    }
    // 只有完全无参数时才自动开浏览器：任何脚本/测试都会带 `--port`，不该弹窗。
    let open_browser = argv.is_empty();
    let root = app_root();
    let port: u16 = arg("--port", &DEFAULT_PORT.to_string()).parse()?;
    // 静态产物与数据目录都是「仓库根相对」；从哪个目录启动都应当一致。
    let static_dir = od_server::paths::absolute(&resolve_path(
        &arg("--static", "web-vite/dist"),
        root.as_ref(),
    ));
    // 数据目录规范成绝对路径：设置页与日志里再也不会出现 `data\projects`。
    let data_dir = od_server::paths::absolute(&resolve_path(&arg("--data", DEFAULT_DATA_DIR), root.as_ref()));

    // 启动逻辑在 `od_server::daemon`（桌面壳共用同一份实现）。
    let mut config = DaemonConfig::new(port, static_dir, data_dir);
    // 开发用种子数据：只在显式传 `--seed` 时写入。
    config.seed = std::env::args().any(|value| value == "--seed");

    let handle = od_server::daemon::serve(config).await?;
    if open_browser {
        open_in_browser(&handle.url);
    }
    // 命令行模式：一直伺服到进程被杀。
    handle.wait().await;
    Ok(())
}

/// `odr mcp [--daemon-url <url> | --port <n>]`：stdio MCP 服务端。
///
/// 两种定位方式二选一：IDE 拉起的进程拿不到我们的环境变量，所以安装片段里
/// 直接写死 `--daemon-url`；本机手工调试时用 `--port` 更省事。都没有就报错退出，
/// 绝不猜一个端口然后连错服务。
fn run_mcp(argv: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let daemon_url = mcp_daemon_url(argv)?;
    od_server::mcp::serve(&daemon_url)?;
    Ok(())
}

/// 从参数推导守护进程地址。抽出来是为了能单测（`main.rs` 里的纯逻辑很少）。
fn mcp_daemon_url(argv: &[String]) -> Result<String, String> {
    let mut index = 0;
    let mut url: Option<String> = None;
    let mut port: Option<u16> = None;
    while index < argv.len() {
        match argv[index].as_str() {
            "--daemon-url" => {
                index += 1;
                url = argv.get(index).cloned();
                if url.is_none() {
                    return Err("--daemon-url 缺少取值".to_string());
                }
            }
            "--port" => {
                index += 1;
                port = argv
                    .get(index)
                    .and_then(|value| value.parse::<u16>().ok());
                if port.is_none() {
                    return Err("--port 缺少有效取值".to_string());
                }
            }
            other => return Err(format!("未知参数：{other}")),
        }
        index += 1;
    }
    match (url, port) {
        (Some(url), _) => Ok(url.trim_end_matches('/').to_string()),
        (None, Some(port)) => Ok(od_server::identity::local_base_url(port)),
        (None, None) => Err(
            "mcp 需要 --daemon-url <url> 或 --port <n>；请从设置页复制安装命令".to_string(),
        ),
    }
}

/// 用系统默认浏览器打开控制台地址。
///
/// 失败只提示、不阻断伺服：没有默认浏览器的环境（服务器/容器）依旧能用 API。
fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let outcome = Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let outcome = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let outcome = Command::new("xdg-open").arg(url).spawn();
    if let Err(error) = outcome {
        println!("提示：无法自动打开浏览器（{error}），请手动访问 {url}");
    }
}
