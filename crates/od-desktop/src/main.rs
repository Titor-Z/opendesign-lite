//! 桌面壳入口：在本进程内起守护进程，窗口加载它托管的页面。
//!
//! 三平台同一份代码：
//! - Windows：Tauri 2 + WebView2；
//! - macOS：Tauri 2 + WKWebView；
//! - Linux：Tauri 2 + WebKitGTK。
//!
//! 两个刻意设计：
//! 1. **先起服务再建窗口**。用 `tauri.conf.json` 的静态 `url` 会让窗口早于服务就绪
//!    开始加载，白屏竞态无法消除；这里拿到真实端口后才 `WebviewWindowBuilder`。
//! 2. **不依赖 Tauri 的 async runtime 跑服务**。守护进程跑在专用线程 + 自己的 tokio
//!    runtime 上，关闭时通过通道让它优雅停机（避免 sqlite 留下锁文件）。
//!
//! Windows 上这个 exe 是 GUI 子系统（没有控制台），但 `mcp` 子命令依旧可用：
//! stdio 句柄由拉起它的编程助手提供，与是否有控制台无关。

use std::path::Path;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

/// 守护进程线程的句柄：关闭信号 + 线程句柄（用于等待退出）。
#[derive(Default)]
struct DaemonThread {
    stop: Option<std::sync::mpsc::Sender<()>>,
    join: Option<std::thread::JoinHandle<()>>,
}

/// Tauri 管理的运行期状态。
#[derive(Default)]
struct Runtime(Mutex<DaemonThread>);

/// 资产清单（只用到字段集合，列表内容本身不校验 hash：hash 全量算太慢，
/// 且构建期 `--check` 与 CI 已保证一致；运行时只回答「文件在不在」）。
#[derive(Debug, Deserialize)]
struct AssetManifest {
    version: String,
    files: std::collections::BTreeMap<String, serde_json::Value>,
}

/// 一次安装完整性检查的结果。
#[derive(Debug, Default)]
struct AssetCheck {
    /// 缺失的相对路径（最多记录前 20 条，避免日志爆掉）。
    missing: Vec<String>,
    /// 缺失总数（可能大于 `missing.len()`）。
    missing_total: usize,
    /// 清单本身缺失/损坏时的说明。
    manifest_error: Option<String>,
}

impl AssetCheck {
    /// 是否存在问题（清单缺失/损坏，或任一文件不见）。
    fn is_broken(&self) -> bool {
        self.manifest_error.is_some() || self.missing_total > 0
    }
}

/// 校验安装完整性：清单存在 → 路径能在资源根下找到。
///
/// 为什么只查存在性：全量 sha256 要读 186 MB（实测 6–8 秒），会把启动拖回去；
/// 而「文件被删/被杀软隔离/安装中断」这类真实故障，存在性检查已能全部捕获。
fn verify_assets(root: &Path) -> AssetCheck {
    let mut check = AssetCheck::default();
    let manifest_path = root.join("assets-manifest.json");
    let text = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(error) => {
            check.manifest_error = Some(format!("读不到资源清单 {}：{error}", manifest_path.display()));
            return check;
        }
    };
    let manifest: AssetManifest = match serde_json::from_str(&text) {
        Ok(manifest) => manifest,
        Err(error) => {
            check.manifest_error = Some(format!("资源清单损坏：{error}"));
            return check;
        }
    };
    for key in manifest.files.keys() {
        // 清单 key 用 `/` 分隔，各平台都能直接当相对路径用。
        let absolute = root.join(key.split('/').collect::<Vec<_>>().join(std::path::MAIN_SEPARATOR_STR));
        if absolute.is_file() {
            continue;
        }
        check.missing_total += 1;
        if check.missing.len() < 20 {
            check.missing.push(key.clone());
        }
    }
    let _ = manifest.version;
    check
}

/// 安装不完整的提示页（内联 HTML，数据目录不可写时也能显）。
fn broken_install_page(check: &AssetCheck) -> String {
    let detail = if let Some(error) = check.manifest_error.as_ref() {
        error.clone()
    } else {
        let listed: Vec<String> = check
            .missing
            .iter()
            .map(|key| format!("<li>{}</li>", escape_html(key)))
            .collect();
        format!(
            "共缺少 {} 个资源文件，例如：<ul>{}</ul>",
            check.missing_total,
            listed.join("")
        )
    };
    format!(
        "<!doctype html><html lang=zh-CN><head><meta charset=utf-8>\
         <title>OpenDesign 安装不完整</title>\
         <style>body{{font:15px/1.7 system-ui,'Segoe UI',sans-serif;margin:0;padding:48px;color:#1a1a1a;background:#fafafa}}\
         h1{{font-size:20px;margin:0 0 12px}}code{{background:#ececec;padding:1px 5px;border-radius:4px}}\
         ul{{max-height:240px;overflow:auto;font-family:ui-monospace,Consolas,monospace;font-size:12px}}\
         .box{{max-width:760px;margin:0 auto;background:#fff;border:1px solid #e2e2e2;border-radius:10px;padding:28px 32px}}</style></head>\
         <body><div class=box><h1>安装不完整，无法启动界面</h1>\
         <p>安装包里的随包资源缺失（被杀软隔离、安装中断或被手动改动）。程序本身可用，但页面会白屏。</p>\
         <p>{detail}</p>\
         <p>处理：重新运行安装包（不需要先卸载，用户数据在 <code>AppData</code> / <code>Application Support</code> / <code>~/.local/share</code>，不会被覆盖）。</p>\
         </div></body></html>",
        detail = detail
    )
}

/// 最小 HTML 转义（只在提示页用）。
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 把 HTML 编成 `data:` URL：不依赖本地服务，安装坏了也能显。
fn html_data_url(html: &str) -> String {
    // 只用百分号编码保留字符，避免 crate 依赖；`data:` URL 对中文不友好，
    // 所以先把整个字符串按 UTF-8 字节百分号编码。
    let mut encoded = String::with_capacity(html.len() * 3);
    for byte in html.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("data:text/html;charset=utf-8,{encoded}")
}

/// 把安装完整性问题写进 `logs/integrity.jsonl`（GUI 进程没有控制台，日志是唯一证据）。
fn record_integrity_failure(data_dir: &Path, asset_root: &Path, check: &AssetCheck) {
    let directory = data_dir.join("logs");
    if std::fs::create_dir_all(&directory).is_err() {
        return;
    }
    let record = serde_json::json!({
        "kind": "install-incomplete",
        "assetRoot": asset_root.display().to_string(),
        "manifestError": check.manifest_error,
        "missingTotal": check.missing_total,
        "missingSample": check.missing,
    });
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join("integrity.jsonl"))
    {
        use std::io::Write;
        let _ = writeln!(file, "{record}");
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // `mcp` 子命令：stdio MCP 服务端，不建窗口（与 `odr mcp` 同一实现）。
    if argv.first().map(String::as_str) == Some("mcp") {
        match mcp_daemon_url(&argv[1..]) {
            Ok(url) => {
                od_server::mcp::serve(&url).ok();
                return;
            }
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(2);
            }
        }
    }
    run_gui();
}

/// 桌面模式：解析资源目录 → 起守护进程 → 建窗口 → 等退出时优雅停机。
fn run_gui() {
    let app = tauri::Builder::default()
        // 二次启动只聚焦已有窗口，而不是再起一个服务。
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let resource_dir = app.path().resource_dir()?;
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(od_server::identity::PRODUCT_NAME)
                .inner_size(1280.0, 900.0)
                // 上游 Electron 主窗口的最小尺寸；再小分隔布局会重叠。
                .min_inner_size(900.0, 600.0)
                .build()?;
            let handle = app.handle().clone();

            // 启动编排放到后台线程：窗口先出内置占位页（瞬时首帧），
            // 校验与插件扫描完成后再把窗口导航到真实页面。
            // 否则首帧时间就等于「1.4 万个文件的 stat + 478 个插件的摘要」。
            std::thread::Builder::new()
                .name("od-bootstrap".to_string())
                .spawn(move || bootstrap(&handle, &window, resource_dir))?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Tauri 初始化失败");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event
            && let Some(state) = app_handle.try_state::<Runtime>()
            && let Ok(mut guard) = state.0.lock()
        {
            stop_daemon(&mut guard);
        }
    });
}

/// 后台编排：资源根 → 完整性校验 → 起守护进程 → 把窗口导航到真实页面。
///
/// 任何一步失败都不弹系统错误框，而是把窗口导航到一张可读的说明页：
/// GUI 进程没有控制台，用户能看到的只有窗口里的东西。
fn bootstrap(app: &tauri::AppHandle, window: &tauri::WebviewWindow, resource_dir: std::path::PathBuf) {
    // 打包后资源在 `resource_dir`（Tauri resources）；开发时没有该布局，
    // 回落到「向上找到的仓库根」，否则从 target/debug 直接启动会找不到资产。
    if resource_dir.join("assets-vendor").is_dir() {
        // 资源根必须在任何资产访问之前注入：插件扫描、技能列表、设计系统都读它。
        unsafe {
            std::env::set_var(od_env::ASSET_ROOT_ENV, &resource_dir);
        }
    }
    let asset_root = od_env::asset_root();
    let data_dir = od_server::paths::default_data_dir().unwrap_or_else(|| asset_root.join("data"));

    if let Err(error) = std::fs::create_dir_all(&data_dir) {
        navigate(
            window,
            &html_data_url(&message_page("无法创建数据目录", &error.to_string())),
        );
        return;
    }

    let config = od_server::daemon::DaemonConfig::new(
        od_server::identity::DEFAULT_PORT,
        asset_root.join("web-vite/dist"),
        data_dir.clone(),
    );
    match start_daemon_thread(app, config) {
        Ok(url) => navigate(window, &url),
        Err(error) => {
            navigate(
                window,
                &html_data_url(&message_page("本地服务启动失败", &error.to_string())),
            );
            return;
        }
    }

    // 安装完整性放到界面可用之后：校验要对 1.4 万个文件做 stat，在 Windows 上
    // 实测 3–6 秒——压到启动路径上就是把「能用」换成「看着像卡住」。
    // 真的缺资源时，几秒后窗口会被换成说明页，也不会让用户对着白屏猜。
    let verify_window = window.clone();
    std::thread::Builder::new()
        .name("od-integrity".to_string())
        .spawn(move || {
            let check = verify_assets(&asset_root);
            if check.is_broken() {
                record_integrity_failure(&data_dir, &asset_root, &check);
                navigate(&verify_window, &html_data_url(&broken_install_page(&check)));
            }
        })
        .ok();
}

/// 把窗口导航到一个 URL（解析失败就忽略：至少保住了占位页）。
fn navigate(window: &tauri::WebviewWindow, url: &str) {
    if let Ok(parsed) = url.parse() {
        let _ = window.navigate(parsed);
    }
}

/// 通用说明页（启动失败类错误用）。
fn message_page(title: &str, detail: &str) -> String {
    format!(
        "<!doctype html><html lang=zh-CN><head><meta charset=utf-8><title>{title}</title>\
         <style>body{{font:15px/1.7 system-ui,'Segoe UI',sans-serif;margin:0;padding:48px;background:#fafafa;color:#1a1a1a}}\
         h1{{font-size:20px;margin:0 0 12px}}.box{{max-width:760px;margin:0 auto;background:#fff;border:1px solid #e2e2e2;border-radius:10px;padding:28px 32px}}\
         pre{{white-space:pre-wrap;word-break:break-all;background:#f4f4f4;padding:12px;border-radius:8px;font-size:13px}}</style></head>\
         <body><div class=box><h1>{title}</h1><pre>{detail}</pre></div></body></html>",
        title = escape_html(title),
        detail = escape_html(detail)
    )
}

/// 在专用线程上启动守护进程，返回可加载的地址。
///
/// 线程里自建 tokio runtime：不让服务生命期与 Tauri 的 runtime 绑在一起，
/// 关闭顺序才是明确的（先停服务，再退进程）。
fn start_daemon_thread(
    app: &tauri::AppHandle,
    config: od_server::daemon::DaemonConfig,
) -> Result<String, Box<dyn std::error::Error>> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<String, String>>();
    let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();

    let join = std::thread::Builder::new()
        .name("od-daemon".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready_tx.send(Err(format!("创建 runtime 失败：{error}")));
                    return;
                }
            };
            let daemon = match runtime.block_on(od_server::daemon::serve(config)) {
                Ok(daemon) => daemon,
                Err(error) => {
                    let _ = ready_tx.send(Err(format!("守护进程启动失败：{error}")));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(daemon.url.clone()));
            // 等窗口关闭时发来的停止信号。
            let _ = stop_rx.recv();
            runtime.block_on(daemon.shutdown());
        })?;

    let url = match ready_rx.recv() {
        Ok(Ok(url)) => url,
        Ok(Err(message)) => return Err(message.into()),
        Err(_) => return Err("守护进程线程提前退出".into()),
    };

    app.manage(Runtime(Mutex::new(DaemonThread {
        stop: Some(stop_tx),
        join: Some(join),
    })));
    Ok(url)
}

/// 发停止信号并等待守护进程线程结束（幂等）。
fn stop_daemon(state: &mut DaemonThread) {
    if let Some(stop) = state.stop.take() {
        let _ = stop.send(());
    }
    if let Some(join) = state.join.take() {
        let _ = join.join();
    }
}

/// 从参数推导守护进程地址（`--daemon-url <url>` 或 `--port <n>`）。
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
                port = argv.get(index).and_then(|value| value.parse::<u16>().ok());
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个临时资源根：清单里声明两个文件，实际只写一个。
    fn fixture(name: &str, with_manifest: bool, write_both: bool) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("od-desktop-{name}"));
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(root.join("assets-vendor")).expect("建目录");
        std::fs::write(root.join("assets-vendor/a.txt"), b"a").expect("写文件");
        if write_both {
            std::fs::write(root.join("assets-vendor/b.txt"), b"b").expect("写文件");
        }
        if with_manifest {
            let manifest = serde_json::json!({
                "version": "0.2.0",
                "files": { "assets-vendor/a.txt": {}, "assets-vendor/b.txt": {} }
            });
            std::fs::write(root.join("assets-manifest.json"), manifest.to_string()).expect("写清单");
        }
        root
    }

    /// 资源齐全时不应报问题。
    #[test]
    fn complete_install_passes() {
        let root = fixture("complete", true, true);
        let check = verify_assets(&root);
        assert!(!check.is_broken(), "{check:?}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// 少一个文件：计数为 1，并记录具体路径（安装器中断的典型形态）。
    #[test]
    fn missing_file_is_reported_with_path() {
        let root = fixture("missing-file", true, false);
        let check = verify_assets(&root);
        assert!(check.is_broken());
        assert_eq!(check.missing_total, 1);
        assert_eq!(check.missing, vec!["assets-vendor/b.txt".to_string()]);
        std::fs::remove_dir_all(&root).ok();
    }

    /// 清单本身缺失：不能默默放行（否则就退化成白屏）。
    #[test]
    fn missing_manifest_is_broken() {
        let root = fixture("missing-manifest", false, true);
        let check = verify_assets(&root);
        assert!(check.is_broken());
        assert!(check.manifest_error.is_some());
        std::fs::remove_dir_all(&root).ok();
    }

    /// 提示页必须能定位到具体文件，且做过 HTML 转义。
    #[test]
    fn broken_page_lists_paths_and_escapes() {
        let mut check = AssetCheck::default();
        check.missing_total = 1;
        check.missing.push("assets-vendor/<script>.txt".to_string());
        let page = broken_install_page(&check);
        assert!(page.contains("安装不完整"));
        assert!(page.contains("&lt;script&gt;"), "{page}");
        assert!(!page.contains("<script>.txt"));
        assert!(html_data_url(page.as_str()).starts_with("data:text/html;charset=utf-8,"));
    }
}
