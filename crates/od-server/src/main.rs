//! 本地服务入口：同源托管前端产物 + API，端口与上游一致（7456）。
//!
//! 用法：
//!   cargo run -p od-server -- [--port 7456] [--static web-vite/dist] [--data data]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use od_server::http::{AppState, router};
use od_server::schema_init::init_database;
use rusqlite::Connection;

fn arg(name: &str, fallback: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|value| value == name)
        .and_then(|index| args.get(index + 1).cloned())
        .unwrap_or_else(|| fallback.to_string())
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = arg("--port", "7456").parse()?;
    let static_dir = PathBuf::from(arg("--static", "web-vite/dist"));
    let data_dir = PathBuf::from(arg("--data", "data"));
    std::fs::create_dir_all(&data_dir)?;

    let connection = Connection::open(data_dir.join("opendesign.db"))?;
    init_database(&connection)?;

    // 开发用种子数据：目前还没有「创建项目」的接口，黄金旅程需要一条真实行。
    // 只在显式传 --seed 时写入，且不会覆盖已有数据。
    if std::env::args().any(|value| value == "--seed") {
        let count: i64 =
            connection.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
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
    }

    let state = AppState::new(connection, data_dir.join("critique-artifacts"), 262_144)
        .with_missing_calls_log(data_dir.join("..").join("logs").join("missing-calls.jsonl"))
        .with_static_dir(static_dir.clone())
        .with_data_dir(data_dir.clone());

    let app = router(Arc::new(state));
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(address).await?;

    println!("OpenDesign Lite 监听 http://127.0.0.1:{port}");
    if static_dir.is_dir() {
        println!("静态产物：{}", static_dir.display());
    } else {
        println!(
            "警告：静态产物目录不存在（{}），只有 API 可用",
            static_dir.display()
        );
    }
    println!("未实现调用会记录到 logs/missing-calls.jsonl");

    axum::serve(listener, app).await?;
    Ok(())
}
