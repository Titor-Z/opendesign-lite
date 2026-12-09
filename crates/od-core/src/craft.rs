//! craft 规范的解析与拼装，一比一移植上游 `apps/daemon/src/craft.ts`。
//!
//! 上游两个函数拆成两半：
//! - `resolveCraftRequirements`：纯计算，决定本次运行要哪几段 craft 规范。
//! - `loadCraftSections`：读文件并拼装成 markdown，本 crate 只负责拼装，
//!   文件内容由调用方按 slug 提供（见 [`assemble_sections`]）。

use serde::{Deserialize, Serialize};

/// 上游 `ResolveCraftRequirementsInput`。
///
/// JS 中 `undefined` 与 `null` 在该函数里等价（都按"没有值"处理），
/// 因此这里统一收敛为 `Option`。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CraftInput {
    /// 网页克隆任务：整条链路短路，不加载任何 craft 规范。
    pub is_web_clone_run: bool,
    /// 产物类型，`deck` 表示演示文稿。
    pub metadata_kind: Option<String>,
    /// skill 声明的模式集合（如 `deck`）。
    pub skill_modes: Option<Vec<String>>,
    /// 自由输入但意图为 deck 的信号。
    pub freeform_deck_signal: bool,
    /// skill 显式要求的规范段。
    pub skill_requires: Vec<String>,
    /// 设计系统声明的规范段。
    pub design_system_applies: Vec<String>,
    /// 设计系统声明豁免的规范段。
    pub design_system_exemptions: Vec<String>,
}

/// 判断 slug 是否合法。上游用正则 `^[a-z0-9][a-z0-9-]*$`，
/// 这两个字符类都是 ASCII，因此用字符判断等价且更快。
fn is_valid_slug(slug: &str) -> bool {
    let mut chars = slug.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let first_ok = first.is_ascii_lowercase() || first.is_ascii_digit();
    first_ok && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// 上游 `normalizeCraftSlugs`：去空白、转小写、丢弃非法值、按首次出现去重。
fn normalize_craft_slugs<'a>(values: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for value in values {
        let slug = value.trim().to_lowercase();
        if !is_valid_slug(&slug) || seen.contains(&slug) {
            continue;
        }
        seen.push(slug);
    }
    seen
}

/// 上游 `resolveCraftRequirements`：决定本次运行的 craft 段列表。
///
/// deck 项目的排版基线是运行时不变式，不依赖 skill 是否声明：官方 deck 插件
/// 的 `skill_id` 可能为空，自由输入的 deck 请求同样如此，缺了这条回退会丢掉
/// `craft/typography.md` 里的中文行距规则。
pub fn resolve_craft_requirements(input: &CraftInput) -> Vec<String> {
    if input.is_web_clone_run {
        return Vec::new();
    }

    let modes = normalize_craft_slugs(input.skill_modes.as_ref().unwrap_or(&Vec::new()).iter());
    let is_deck_project =
        input.metadata_kind.as_deref() == Some("deck") || modes.iter().any(|m| m == "deck");
    let metadata_is_empty_or_other = match input.metadata_kind.as_deref() {
        None | Some("") | Some("other") => true,
        Some(_) => false,
    };
    let is_freeform_deck =
        modes.is_empty() && metadata_is_empty_or_other && input.freeform_deck_signal;

    let mut requested_values: Vec<String> = Vec::new();
    requested_values.extend(input.skill_requires.iter().cloned());
    requested_values.extend(input.design_system_applies.iter().cloned());
    if is_deck_project || is_freeform_deck {
        requested_values.push("typography".to_string());
    }
    let requested = normalize_craft_slugs(requested_values.iter());

    let excluded = normalize_craft_slugs(input.design_system_exemptions.iter());
    requested
        .into_iter()
        .filter(|slug| !excluded.contains(slug))
        .collect()
}

/// 上游 `loadCraftSections` 的拼装部分：每段前加三级标题，段间以分隔线相连。
///
/// `sections` 是调用方成功读到的 `(slug, 文件正文)`；正文为空白时跳过，
/// 与上游"文件缺失静默跳过"的行为一致。
pub fn assemble_sections<'a>(
    requested: impl IntoIterator<Item = &'a String>,
    mut read: impl FnMut(&str) -> Option<String>,
) -> CraftSections {
    let mut seen: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    let mut sections: Vec<String> = Vec::new();
    for raw in requested {
        let slug = raw.trim().to_lowercase();
        if !is_valid_slug(&slug) || seen.contains(&slug) {
            continue;
        }
        seen.push(slug.clone());
        let Some(text) = read(&slug) else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        parts.push(format!("### {slug}\n\n{trimmed}"));
        sections.push(slug);
    }
    CraftSections {
        body: parts.join("\n\n---\n\n"),
        sections,
    }
}

/// 上游 `loadCraftSections` 的返回值。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftSections {
    /// 拼接后的 markdown 正文。
    pub body: String,
    /// 实际解析成功的 slug，按请求顺序。
    pub sections: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenResolve {
        input: CraftInput,
        out: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenSections {
        craft_dir: String,
        requested: Vec<String>,
        out: CraftSections,
    }

    /// 上游真值由 `parity/craft-harness.ts` 生成，每行一个用例。
    const GOLDEN: &str = include_str!("../../../parity/craft-cases.jsonl");

    /// craft 目录：**不要**用 golden 里的 `craftDir`。
    ///
    /// 那是生成真值时上游仓库的绝对路径（`D:/open-design/craft`）。本机恰好
    /// 存在该目录，所以 Windows 上一直“碰巧通过”；CI 的 Linux runner 上没有，
    /// 于是读到空字符串、断言失败。我们的 craft 资产是逐字节副本，直接读本仓库的。
    const CRAFT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets-vendor/craft");

    #[test]
    fn matches_upstream_on_every_recorded_case() {
        let mut resolve_cases = 0;
        let mut sections_cases = 0;
        for line in GOLDEN.lines().filter(|line| !line.trim().is_empty()) {
            let value: serde_json::Value =
                serde_json::from_str(line).expect("golden 行必须是 JSON");
            let function = value
                .get("fn")
                .and_then(|f| f.as_str())
                .expect("golden 行必须有 fn");
            match function {
                "resolve" => {
                    let case: GoldenResolve =
                        serde_json::from_value(value).expect("resolve 用例形状");
                    let actual = resolve_craft_requirements(&case.input);
                    assert_eq!(actual, case.out, "resolve 输入 {:?}", case.input);
                    resolve_cases += 1;
                }
                "sections" => {
                    let case: GoldenSections =
                        serde_json::from_value(value).expect("sections 用例形状");
                    let dir = std::path::PathBuf::from(CRAFT_DIR);
                    assert!(
                        dir.is_dir(),
                        "craft 目录不存在：{}（golden 里记的是上游路径 {}，这里应读本仓库副本）",
                        dir.display(),
                        case.craft_dir
                    );
                    let actual = assemble_sections(&case.requested, |slug| {
                        std::fs::read_to_string(dir.join(format!("{slug}.md"))).ok()
                    });
                    assert_eq!(actual, case.out, "sections 请求 {:?}", case.requested);
                    sections_cases += 1;
                }
                other => panic!("未知用例类型 {other}"),
            }
        }
        assert!(resolve_cases > 4000, "resolve 用例过少：{resolve_cases}");
        assert!(sections_cases >= 10, "sections 用例过少：{sections_cases}");
    }

    #[test]
    fn rejects_invalid_slugs() {
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug("-leading"));
        assert!(!is_valid_slug("bad slug"));
        assert!(!is_valid_slug("中文"));
        assert!(is_valid_slug("color"));
        assert!(is_valid_slug("a11y-baseline"));
        assert!(is_valid_slug("2x"));
    }

    #[test]
    fn web_clone_short_circuits() {
        let input = CraftInput {
            is_web_clone_run: true,
            metadata_kind: Some("deck".to_string()),
            skill_requires: vec!["color".to_string()],
            ..CraftInput::default()
        };
        assert!(resolve_craft_requirements(&input).is_empty());
    }

    #[test]
    fn deck_adds_typography_and_exemptions_remove_it() {
        let input = CraftInput {
            metadata_kind: Some("deck".to_string()),
            design_system_exemptions: vec!["typography".to_string()],
            ..CraftInput::default()
        };
        assert!(resolve_craft_requirements(&input).is_empty());

        let kept = CraftInput {
            metadata_kind: Some("deck".to_string()),
            ..CraftInput::default()
        };
        assert_eq!(
            resolve_craft_requirements(&kept),
            vec!["typography".to_string()]
        );
    }
}
