//! 发给 agent 的系统指令串。
//!
//! 上游把它叫作 `daemonSystemPrompt`（`composeDaemonSystemPrompt` 的输出），
//! 在发给 agent 的正文里以 `# Instructions (read first)` 前置到用户请求之前
//! （`runtimes/chat-prompt-inputs.ts` 的 `composeChatAgentTextPayload`）。
//! 缺少这一半，agent 只会用自己的默认人设回答——「我是编程助手」bug 的根因。
//!
//! 本实现的指令串由**上游代码生成**（`node parity/harness.ts --system
//! --locale=<locale>`，走的是上游 `serializeOdNextPromptBundleV2`），
//! 资产嵌入本模块，保证与上游逐字节一致。当前 en 与 zh-CN 生成结果相同
//! （策略正文为英文），保留两份以便将来分化。

/// 英文指令串（上游生成，86357 字节）。
const SYSTEM_EN: &str = include_str!("../../../assets-vendor/prompt/system-en.txt");

/// 简体中文指令串（上游生成；当前与英文相同）。
const SYSTEM_ZH_CN: &str = include_str!("../../../assets-vendor/prompt/system-zh-CN.txt");

/// 按 locale 取指令串；未知 locale 回退英文（上游对缺省 locale 的行为一致）。
pub fn for_locale(locale: &str) -> &'static str {
    match locale {
        "zh-CN" | "zh" | "zh-CN.UTF-8" => SYSTEM_ZH_CN,
        _ => SYSTEM_EN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_prompt_is_the_generated_slice() {
        // 切片以 bundle 的 context 段收尾：不含用户请求元素体（指令正文中
        // 对该标签名的引用属于 bundle 本体，照抄上游，不许删）。
        assert!(SYSTEM_EN.starts_with("<open_design_prompt_bundle"));
        assert!(!SYSTEM_EN.contains("</user_first_prompt>"));
        assert!(SYSTEM_EN.trim_end().ends_with("</context>"));
    }

    #[test]
    fn unknown_locale_falls_back_to_english() {
        assert_eq!(for_locale("fr"), for_locale("en"));
        assert_eq!(for_locale("zh-CN"), SYSTEM_ZH_CN);
    }
}
