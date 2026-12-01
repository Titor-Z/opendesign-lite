//! 子进程抽象的**决策部分**：怎么启动一个 agent、怎么把提示词送进去。
//!
//! 上游把每个 agent 的差异收敛进 `runtimes/defs/*.ts`（28 个定义），
//! 我们只搬需要的两个：`pi` 与 `opencode`。
//!
//! 这里刻意不含「读 stdout、解析事件」——那部分必须对着**真实子进程输出**
//! 写，靠猜事件名只会写出一个看起来对、跑起来全是未知类型的东西。
//! 事件映射见 `docs/Taolun.md` 的下一轮计划：先录一段真实 `pi --mode rpc`
//! 会话，再照它写 golden。

use serde_json::{Map, Value, json};

pub mod pi_events;
pub mod runtime;

/// 提示词怎么交给子进程。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptTransport {
    /// 作为 argv 传（会把长提示词摊到命令行上，慎用）。
    Argv,
    /// 写进 stdin，然后关闭 stdin。
    Stdin,
    /// 走 stdin 的 JSON-RPC 命令通道。
    Rpc,
}

/// 一个 agent 的启动描述。
#[derive(Debug, Clone, PartialEq)]
pub struct AgentSpec {
    /// 稳定 id（`pi` / `opencode`）。
    pub id: &'static str,
    /// 展示名。
    pub name: &'static str,
    /// 可执行文件名（走 PATH，或由调用方给绝对路径覆盖）。
    pub bin: &'static str,
    /// 固定参数（模型/思考强度之外的部分）。
    pub args: Vec<String>,
    /// 提示词投递方式。
    pub transport: PromptTransport,
}

/// 模型与思考强度的选择。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunOptions {
    /// 模型 id；`None` 或 `"default"` 表示不指定。
    pub model: Option<String>,
    /// 思考强度；`None` 或 `"default"` 表示不指定。
    pub reasoning: Option<String>,
    /// 工作目录。
    pub cwd: Option<String>,
}

/// `pi` 的启动参数。照抄上游 `runtimes/defs/pi.ts`：
/// 固定 `--mode rpc`；模型与思考强度只在非 `default` 时追加。
pub fn pi_args(options: &RunOptions) -> Vec<String> {
    let mut args = vec!["--mode".to_string(), "rpc".to_string()];
    if let Some(model) = options.model.as_deref()
        && !model.is_empty()
        && model != "default"
    {
        args.push("--model".to_string());
        args.push(model.to_string());
    }
    if let Some(reasoning) = options.reasoning.as_deref()
        && !reasoning.is_empty()
        && reasoning != "default"
    {
        args.push("--thinking".to_string());
        args.push(reasoning.to_string());
    }
    args
}

/// `opencode` 的启动参数。照抄上游 `runtimes/defs/opencode.ts` 的形状：
/// `run` 子命令 + 工作目录 + 会话恢复 + 模型；提示词走 stdin（不在 argv 里）。
pub fn opencode_args(options: &RunOptions, resume_session_id: Option<&str>) -> Vec<String> {
    let mut args = vec!["run".to_string()];
    if let Some(cwd) = options.cwd.as_deref()
        && !cwd.is_empty()
    {
        args.push("--dir".to_string());
        args.push(cwd.to_string());
    }
    if let Some(session) = resume_session_id
        && !session.is_empty()
    {
        args.push("--session".to_string());
        args.push(session.to_string());
    }
    if let Some(model) = options.model.as_deref()
        && !model.is_empty()
        && model != "default"
    {
        args.push("--model".to_string());
        args.push(model.to_string());
    }
    args
}

/// 两个受支持 agent 的规格。
pub fn spec_for(id: &str, options: &RunOptions) -> Option<AgentSpec> {
    match id {
        "pi" => Some(AgentSpec {
            id: "pi",
            name: "Pi",
            bin: "pi",
            args: pi_args(options),
            transport: PromptTransport::Rpc,
        }),
        "opencode" => Some(AgentSpec {
            id: "opencode",
            name: "OpenCode",
            bin: "opencode",
            args: opencode_args(options, None),
            transport: PromptTransport::Stdin,
        }),
        _ => None,
    }
}

/// 上游 RPC 命令的编码形状：`{"id":…,"type":…,…params}\n`。
///
/// 顺序是固定的：先 `id`、再 `type`、再其余字段——上游就是这么写的
/// （`{ id, type, ...params }`），换个顺序不影响语义但会影响 golden 对拍。
pub fn encode_rpc_command(id: &str, kind: &str, params: &Value) -> String {
    let mut object = Map::new();
    object.insert("id".to_string(), json!(id));
    object.insert("type".to_string(), json!(kind));
    if let Some(record) = params.as_object() {
        for (key, value) in record {
            if key == "id" || key == "type" {
                continue;
            }
            object.insert(key.clone(), value.clone());
        }
    }
    format!("{}\n", Value::Object(object))
}

/// 把提示词包成 pi 的 `prompt` 命令。
pub fn pi_prompt_command(id: &str, prompt: &str) -> String {
    encode_rpc_command(id, "prompt", &json!({ "prompt": prompt }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> RunOptions {
        RunOptions::default()
    }

    #[test]
    fn pi_defaults_to_rpc_mode() {
        assert_eq!(pi_args(&options()), vec!["--mode", "rpc"]);
    }

    #[test]
    fn pi_appends_model_and_thinking_only_when_set() {
        let with = RunOptions {
            model: Some("openai/gpt-5".to_string()),
            reasoning: Some("high".to_string()),
            cwd: None,
        };
        assert_eq!(
            pi_args(&with),
            vec![
                "--mode",
                "rpc",
                "--model",
                "openai/gpt-5",
                "--thinking",
                "high"
            ]
        );

        // `default` 不上命令行：上游对这两个值都显式跳过。
        let defaults = RunOptions {
            model: Some("default".to_string()),
            reasoning: Some("default".to_string()),
            cwd: None,
        };
        assert_eq!(pi_args(&defaults), vec!["--mode", "rpc"]);
    }

    #[test]
    fn opencode_puts_prompt_on_stdin_not_argv() {
        let spec = spec_for("opencode", &options()).expect("有 opencode");
        assert_eq!(spec.transport, PromptTransport::Stdin);
        assert_eq!(spec.args, vec!["run"]);
        assert!(
            !spec.args.iter().any(|arg| arg.contains(' ')),
            "提示词不应出现在参数里"
        );
    }

    #[test]
    fn opencode_resume_and_dir_flags() {
        let with_dir = RunOptions {
            cwd: Some("/tmp/project".to_string()),
            ..RunOptions::default()
        };
        assert_eq!(
            opencode_args(&with_dir, Some("ses_123")),
            vec!["run", "--dir", "/tmp/project", "--session", "ses_123"]
        );
    }

    #[test]
    fn unknown_agent_is_rejected() {
        assert!(spec_for("claude", &options()).is_none());
    }

    #[test]
    fn rpc_command_shape_matches_upstream() {
        assert_eq!(
            pi_prompt_command("req-1", "hello"),
            "{\"id\":\"req-1\",\"type\":\"prompt\",\"prompt\":\"hello\"}\n"
        );
    }

    #[test]
    fn rpc_command_does_not_let_params_override_id_or_type() {
        let encoded = encode_rpc_command(
            "req-1",
            "prompt",
            &json!({"id": "evil", "type": "x", "a": 1}),
        );
        assert!(encoded.starts_with("{\"id\":\"req-1\",\"type\":\"prompt\""));
        assert!(encoded.contains("\"a\":1"));
    }
}
