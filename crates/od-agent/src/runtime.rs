//! 真正把 agent 子进程拉起来。
//!
//! 与上一层的分工：`pi_events` 只认字节，这里只认进程。两者都不碰 HTTP。
//!
//! Windows 注意：PATH 上的 `pi` 是 `.cmd` 壳，`Command` 直接跑它会失败。
//! 我们按 `pi.cmd` 里的真实命令行去调 `node <pi-launcher.js>`；需要换路径时
//! 用环境变量 `OD_PI_LAUNCHER` 覆盖（测试就是靠这个注入假 agent 的）。

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use crate::RunOptions;
use crate::pi_events::{PiEvent, map_event};

/// 一个跑起来的 agent 会话。
pub struct AgentSession {
    /// 事件通道：子进程每吐一条协议事件就送一个。
    pub events: Receiver<PiEvent>,
    /// 租约：drop 时杀掉子进程，避免留下孤儿。
    child: Child,
}

impl Drop for AgentSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 默认的 pi 启动入口（Windows 上是 launcher 脚本）。
fn default_launcher() -> String {
    if let Ok(override_path) = std::env::var("OD_PI_LAUNCHER")
        && !override_path.trim().is_empty()
    {
        return override_path;
    }
    // ① 标准安装路径：`~/.pi/agent/bin/pi-launcher.js`。
    if let Some(home) = od_env::home_dir() {
        let script = home.join(".pi").join("agent").join("bin").join("pi-launcher.js");
        if script.is_file() {
            return script.to_string_lossy().to_string();
        }
    }
    // ② PATH 上的 `pi`：macOS/Linux 经桌面图标启动时，@① 之外的安装方式（如 npm 全局）
    //    只能靠平台环境层的 effective_path 找到。
    if let Some(found) = od_env::which("pi") {
        return found.to_string_lossy().to_string();
    }
    // ③ 兜底：保持旧行为，让错误信息里出现一个可读的预期路径。
    let home = od_env::home_dir().unwrap_or_default();
    format!("{}/.pi/agent/bin/pi-launcher.js", home.display())
}

/// 跑 pi 的 JS 运行时：优先 `node`，没有就回落 `bun`。
///
/// od-patch: LM-030 上游假定用户一定装了 Node。实际用户的安装方式是 **bun**，
/// 机器上可能根本没 `node`；而 `pi-launcher.js` 本身是个普通 JS 文件，
/// bun 直接就能跑。不回落就会出现「检测到了但启动失败」。
fn js_runtime_bin() -> String {
    if let Ok(override_path) = std::env::var("OD_NODE_BIN")
        && !override_path.trim().is_empty()
    {
        return override_path;
    }
    // GUI 启动时 `node` 常常不在 PATH 里；先解析成绝对路径，找不到再交给系统。
    for runtime in ["node", "bun"] {
        if let Some(path) = od_env::which(runtime) {
            return path.to_string_lossy().to_string();
        }
    }
    "node".to_string()
}

/// 读 stdout，逐行映射成事件；读完了就关掉通道。
fn pump(stdout: ChildStdout, sender: std::sync::mpsc::Sender<PiEvent>) {
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(raw) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if let Some(event) = map_event(&raw)
            && sender.send(event).is_err()
        {
            return;
        }
    }
}

/// 拉起 pi 并把提示词作为 RPC 命令送进去。
///
/// `cwd` 传给子进程作为工作目录：上游按项目目录启动 agent
/// （opencode 用 `--dir`，pi 靠 prompt 里的资源路径，但进程 cwd 同样是项目目录）。
/// 不传就沿用服务进程的工作目录——那是「agent 回答的是当前项目」这个 bug 的根因。
pub fn spawn_pi(prompt: &str, options: &RunOptions) -> std::io::Result<AgentSession> {
    spawn_pi_in(prompt, options, None)
}

/// 带工作目录的版本。
pub fn spawn_pi_in(
    prompt: &str,
    options: &RunOptions,
    cwd: Option<&std::path::Path>,
) -> std::io::Result<AgentSession> {
    let launcher = default_launcher();
    let stdin_pipe = Stdio::piped();
    let stdout_pipe = Stdio::piped();
    let stderr_null = Stdio::null();
    let runtime = js_runtime_bin();
    let args = crate::pi_args(options);
    let mut command = Command::new(runtime);
    command.arg(&launcher);
    command.args(args);
    // 子进程必须拿到可用 PATH：`pi` 自己会再拉 `node` 与其它工具。
    command.env("PATH", od_env::effective_path());
    command.stdin(stdin_pipe);
    command.stdout(stdout_pipe);
    command.stderr(stderr_null);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let mut child = command.spawn()?;

    if let Some(stdin) = child.stdin.as_mut() {
        // 字段名必须是 `message`（上游 session.ts 的 sendPromptCommand）。
        let command =
            crate::encode_rpc_command("1", "prompt", &serde_json::json!({ "message": prompt }));
        stdin.write_all(command.as_bytes())?;
        stdin.flush()?;
    }

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("子进程没有 stdout"))?;
    let (sender, events) = channel();
    std::thread::spawn(move || pump(stdout, sender));

    Ok(AgentSession { events, child })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用假的 agent 脚本跑一次完整会话：不花额度、可重复。
    #[test]
    fn spawns_a_fake_agent_and_receives_events() {
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-pi.mjs");
        // SAFETY：测试内串行执行，仅设置进程内环境变量。
        unsafe {
            std::env::set_var("OD_PI_LAUNCHER", &script);
        }
        let session = spawn_pi("hello", &RunOptions::default()).expect("拉起假 agent");
        let mut kinds = Vec::new();
        for event in session.events.iter().take(8) {
            kinds.push(match event {
                PiEvent::AgentStarted => "agent_start",
                PiEvent::TextDelta(_) => "text",
                PiEvent::ThinkingDelta(_) => "thinking",
                PiEvent::AgentEnded => "end",
                PiEvent::Response { .. } => "response",
                _ => "other",
            });
        }
        assert!(kinds.contains(&"response"), "实际：{kinds:?}");
        assert!(kinds.contains(&"text"), "实际：{kinds:?}");
        assert!(kinds.contains(&"end"), "实际：{kinds:?}");
    }
}
