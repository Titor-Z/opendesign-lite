//! 守护进程的启动与关闭：命令行（`odr`）与桌面壳（`od-desktop`）共用同一份实现。
//!
//! 为什么从 `main.rs` 抽出来：桌面壳要在**同一个进程**里起服务，并且需要知道
//! 「实际绑定到哪个端口」。spawn 子进程再嗅端口既慢又不可靠（端口占用、启动失败
//! 都只能靠超时猜），所以启动逻辑必须是可调用的库函数。
//!
//! 端口策略：先试请求的端口（默认来自 `project.config.toml` 的 7456），
//! 被占用就顺延，最多试 20 个；传 0 则直接向系统要一个空闲端口。
//! 前端全部使用同源相对路径，因此真实端口不必固定。

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::Connection;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::http::{AppState, router};
use crate::identity::{PRODUCT_NAME, local_base_url};
use crate::schema_init::init_database;

/// 启动一次守护进程需要的全部输入。
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    /// 期望端口；0 表示由系统分配。
    pub port: u16,
    /// 前端静态产物目录（绝对路径）。
    pub static_dir: PathBuf,
    /// 数据目录（绝对路径，存放 sqlite 与日志）。
    pub data_dir: PathBuf,
    /// 是否写入开发用种子项目（`--seed`）。
    pub seed: bool,
}

impl DaemonConfig {
    /// 建配置；调用方负责把相对路径解析成绝对路径。
    pub fn new(port: u16, static_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            port,
            static_dir,
            data_dir,
            seed: false,
        }
    }
}

/// 已启动的守护进程。
pub struct DaemonHandle {
    /// 实际监听的端口（可能因占用而顺延）。
    pub port: u16,
    /// 可直接交给 WebView 或浏览器的地址。
    pub url: String,
    shutdown: Option<oneshot::Sender<()>>,
    join: Option<JoinHandle<()>>,
}

impl DaemonHandle {
    /// 触发优雅关闭并等待伺服任务结束（关窗时调用，避免 sqlite 留下锁文件）。
    pub async fn shutdown(mut self) {
        if let Some(sender) = self.shutdown.take() {
            let _ = sender.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.await;
        }
    }

    /// 一直等到服务自行结束（命令行模式的用法）。
    pub async fn wait(mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.await;
        }
    }
}

/// 绑定监听端口：占用则顺延，最多 20 次。
///
/// 顺延而不是报错，是为了「上一次没退干净」或「用户自己开了别的服务」不至于
/// 让桌面应用直接起不来；真实端口通过 `DaemonHandle::port` 回传。
async fn bind(preferred: u16) -> std::io::Result<tokio::net::TcpListener> {
    let attempts = if preferred == 0 { 1 } else { 20 };
    let mut last_error = None;
    for offset in 0..attempts {
        let candidate = if preferred == 0 { 0 } else { preferred + offset };
        let address = SocketAddr::from(([127, 0, 0, 1], candidate));
        match tokio::net::TcpListener::bind(address).await {
            Ok(listener) => return Ok(listener),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| std::io::Error::other("没有可用端口")))
}

/// 启动守护进程：建库 → 初始化插件 → 迁移项目 → 绑定端口 → 后台伺服。
///
/// 返回即代表「端口已 listen」，调用方可以立刻把窗口指向 `handle.url`。
pub async fn serve(config: DaemonConfig) -> Result<DaemonHandle, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&config.data_dir)?;
    let connection = Connection::open(config.data_dir.join("opendesign.db"))?;
    init_database(&connection)?;

    // 插件域启动初始化：扫随包插件、灌种子市场（幂等）。
    if let Err(error) = crate::plugin::initialize(&connection) {
        println!("警告：插件初始化失败（{error}），已继续启动");
    }

    // 一次性迁移：旧管理目录（`<data>/projects`）里的项目搬到新默认根
    // （`$HOME/opendesign`）。幂等、不覆盖、不阻断启动。
    match crate::migrate_projects::migrate_managed_projects(&connection, &config.data_dir) {
        Ok(report) => {
            if report.moved > 0 {
                println!("已迁移 {} 个项目到新默认目录", report.moved);
            }
            for (id, reason) in &report.failures {
                println!("警告：项目 {id} 未迁移（{reason}）");
            }
        }
        Err(error) => println!("警告：项目目录迁移失败（{error}），已继续启动"),
    }

    // 开发用种子数据：只在显式要求时写入，且不会覆盖已有数据。
    if config.seed {
        seed_project(&connection)?;
    }

    let listener = bind(config.port).await?;
    let port = listener.local_addr()?.port();
    let url = local_base_url(port);

    let state = AppState::new(
        connection,
        config.data_dir.join("critique-artifacts"),
        262_144,
    )
    .with_missing_calls_log(config.data_dir.join("logs").join("missing-calls.jsonl"))
    .with_static_dir(config.static_dir.clone())
    .with_data_dir(config.data_dir.clone())
    .with_port(port);

    let app = router(Arc::new(state));
    let (shutdown, receiver) = oneshot::channel();

    println!("{PRODUCT_NAME} Lite 监听 {url}");
    println!("数据目录：{}", config.data_dir.display());
    if config.static_dir.is_dir() {
        println!("静态产物：{}", config.static_dir.display());
    } else {
        println!(
            "警告：找不到静态产物（{}），只有 API 可用\n      构建方式：cd web-vite && npm run build",
            config.static_dir.display()
        );
    }
    println!("未实现调用会记录到 logs/missing-calls.jsonl");

    // 伺服放进后台任务：`serve()` 返回后调用方立刻可以建窗口。
    let join = tokio::spawn(async move {
        let served = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = receiver.await;
            })
            .await;
        if let Err(error) = served {
            eprintln!("伺服失败：{error}");
        }
    });

    Ok(DaemonHandle {
        port,
        url,
        shutdown: Some(shutdown),
        join: Some(join),
    })
}

/// 黄金旅程的种子数据：一条项目 + 一条会话（只在表为空时写入）。
fn seed_project(connection: &Connection) -> rusqlite::Result<()> {
    let count: i64 = connection.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
    if count == 0 {
        connection.execute(
            "INSERT INTO projects (id, name, created_at, updated_at) VALUES ('p1', 'Journey', 0, 0)",
            [],
        )?;
        connection.execute(
            "INSERT INTO conversations (id, project_id, title, session_mode, created_at, updated_at)
                 VALUES ('c1', 'p1', 'Journey chat', 'design', 0, 0)",
            [],
        )?;
        println!("已写入种子项目 p1 / 会话 c1");
    }
    Ok(())
}
