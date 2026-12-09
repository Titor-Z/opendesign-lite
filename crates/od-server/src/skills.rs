//! 技能扫描器：`GET /api/skills`。
//!
//! 移植上游 `skills.ts` 的 `listSkills` 与它的归一化函数：
//! 扫多个根目录（第 0 个是用户目录，其余是内置目录），每个 `<dir>/SKILL.md`
//! 解析 frontmatter，按 id 去重时**先到先得**（用户技能覆盖内置同名技能）。
//!
//! 四个归一化不是"给个默认值"那么简单，上游是从正文与描述里**猜**：
//! * `mode`：image / video / audio / deck / design-system / template / prototype
//! * `surface`：未指定时跟随 mode（图片类技能挂在图片面）
//! * `platform`：只对 prototype 有意义，从文案里识别移动端
//! * `scenario`：固定词表，缺省 general，靠关键词猜
//!
//! 少猜一步，前端筛选就会出现"卡片在、筛不出"的静默错误——这正是不能只做
//! 半截的理由。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

/// 一个技能。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    /// 标识（frontmatter 的 name，缺省用目录名）。
    pub id: String,
    /// 名字（与 id 相同，上游如此）。
    pub name: String,
    /// 描述。
    pub description: String,
    /// 触发词。
    pub triggers: Vec<Value>,
    /// 模式。
    pub mode: String,
    /// 展示面。
    pub surface: String,
    /// 来源：`user`（第一个根）或 `built-in`。
    pub source: String,
    /// 需要的 craft 规范。
    pub craft_requires: Vec<String>,
    /// 平台；非 prototype 时为 null。
    pub platform: Option<String>,
    /// 场景。
    pub scenario: String,
    /// 分类。
    pub category: Option<String>,
    /// 预览类型（`od.preview.type`，缺省 html）。
    pub preview_type: String,
    /// 是否有正文。
    pub has_body: bool,
    /// 精选优先级（`od.featured`）。数字越小越靠前，未标注为 None。
    pub featured: Option<f64>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("正则")
}

fn infer_mode_re() -> &'static [(&'static str, Regex)] {
    static SET: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    SET.get_or_init(|| {
        vec![
            (
                "image",
                re(r"(?i)\bimage|poster|illustration|photography|图片|海报|插画"),
            ),
            (
                "video",
                re(r"(?i)\bvideo|motion|shortform|animation|视频|动效|短片"),
            ),
            (
                "audio",
                re(r"(?i)\baudio|music|jingle|tts|sound|音频|音乐|配音|音效"),
            ),
            ("deck", re(r"(?i)\bppt|deck|slide|presentation|幻灯|投影")),
            (
                "design-system",
                re(r"(?i)\bdesign[- ]system|\bdesign\.md|\bdesign tokens"),
            ),
            ("template", re(r"(?i)\btemplate\b")),
        ]
    })
}

fn scenario_rules() -> &'static [(&'static str, Regex)] {
    static SET: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    SET.get_or_init(|| {
        vec![
            (
                "finance",
                re(r"(?i)finance|invoice|expense|budget|p&l|revenue"),
            ),
            ("hr", re(r"(?i)\bhr\b|onboarding|payroll|employee|人事")),
            ("marketing", re(r"(?i)marketing|campaign|brand|landing")),
            (
                "engineering",
                re(r"(?i)runbook|incident|deploy|engineering|sre|api"),
            ),
            (
                "product",
                re(r"(?i)spec|prd|roadmap|product manager|product team"),
            ),
            ("design", re(r"(?i)design system|moodboard|mockup|ui kit")),
            ("sales", re(r"(?i)sales|quote|proposal|lead")),
            ("operations", re(r"(?i)operations|ops|logistics|inventory")),
        ]
    })
}

/// 上游 `inferMode`：按关键词判断，都不中就是 prototype。
fn infer_mode(body: &str, description: &str) -> &'static str {
    let hay = format!("{description}\n{body}").to_lowercase();
    for (mode, pattern) in infer_mode_re() {
        if pattern.is_match(&hay) {
            return mode;
        }
    }
    "prototype"
}

/// 上游 `normalizeMode`。
pub(crate) fn normalize_mode(value: Option<&str>, body: &str, description: &str) -> &'static str {
    const KNOWN: [&str; 8] = [
        "image",
        "video",
        "audio",
        "deck",
        "design-system",
        "template",
        "prototype",
        "utility",
    ];
    match value {
        Some(text) if KNOWN.contains(&text) => KNOWN
            .iter()
            .find(|known| **known == text)
            .copied()
            .unwrap_or("prototype"),
        _ => infer_mode(body, description),
    }
}

/// 上游 `normalizeSurface`：未指定时跟随 mode，其余归 web。
pub(crate) fn normalize_surface(value: Option<&str>, mode: &str) -> &'static str {
    match value.map(|text| text.trim().to_lowercase()) {
        Some(text) if text == "web" || text == "image" || text == "video" || text == "audio" => {
            match text.as_str() {
                "web" => "web",
                "image" => "image",
                "video" => "video",
                _ => "audio",
            }
        }
        _ => match mode {
            "image" => "image",
            "video" => "video",
            "audio" => "audio",
            _ => "web",
        },
    }
}

/// 上游 `normalizePlatform`：只对 prototype 有意义。
pub(crate) fn normalize_platform(
    value: Option<&str>,
    mode: &str,
    body: &str,
    description: &str,
) -> Option<String> {
    if let Some(text) = value
        && (text == "desktop" || text == "mobile")
    {
        return Some(text.to_string());
    }
    if mode != "prototype" {
        return None;
    }
    let hay = format!("{description}\n{body}").to_lowercase();
    if re(r"mobile|phone|ios|android|手机|移动端").is_match(&hay) {
        return Some("mobile".to_string());
    }
    Some("desktop".to_string())
}

/// 上游 `normalizeCategory`：只接受小写字母、数字与连字符。
pub(crate) fn normalize_category(value: Option<&str>) -> Option<String> {
    let slug = value?.trim().to_lowercase();
    if slug.is_empty() {
        return None;
    }
    if !re(r"^[a-z0-9][a-z0-9-]*$").is_match(&slug) {
        return None;
    }
    Some(slug.chars().take(64).collect())
}

/// 上游 `normalizeScenario`：给了就用（小写），否则按关键词猜。
pub(crate) fn normalize_scenario(value: Option<&str>, body: &str, description: &str) -> String {
    if let Some(text) = value {
        let lowered = text.trim().to_lowercase();
        if !lowered.is_empty() {
            return lowered;
        }
    }
    let hay = format!("{description}\n{body}").to_lowercase();
    for (scenario, pattern) in scenario_rules() {
        if pattern.is_match(&hay) {
            return scenario.to_string();
        }
    }
    "general".to_string()
}

/// 上游 `normalizeCraftRequires`：slug 化、去重、保序。
pub(crate) fn normalize_craft_requires(value: Option<&Value>) -> Vec<String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let slug_re = re(r"^[a-z0-9][a-z0-9-]*$");
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let Some(text) = item.as_str() else { continue };
        let slug = text.trim().to_lowercase();
        if slug.is_empty() || !slug_re.is_match(&slug) || !seen.insert(slug.clone()) {
            continue;
        }
        out.push(slug);
    }
    out
}

/// 把 `SKILL.md` 拆成 frontmatter（YAML）与正文。
pub fn parse_frontmatter(raw: &str) -> (Value, String) {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return (Value::Object(serde_json::Map::new()), text.to_string());
    }
    let mut frontmatter = String::new();
    let mut body = String::new();
    let mut closed = false;
    for line in lines {
        if !closed && line.trim() == "---" {
            closed = true;
            continue;
        }
        if closed {
            body.push_str(line);
            body.push('\n');
        } else {
            frontmatter.push_str(line);
            frontmatter.push('\n');
        }
    }
    // frontmatter 解析失败时按空对象处理：一个坏技能不该让整个列表挂掉。
    let parsed = serde_yaml::from_str::<Value>(&frontmatter)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    (parsed, body)
}

fn field<'a>(data: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = data;
    for key in path {
        current = current.get(*key)?;
    }
    (!current.is_null()).then_some(current)
}

fn text_field(data: &Value, path: &[&str]) -> Option<String> {
    field(data, path)
        .and_then(Value::as_str)
        .map(|text| text.to_string())
}

/// 扫一个根目录下的全部技能。
fn scan_root(root: &Path, source: &str) -> Vec<SkillInfo> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let skill_file = dir.join("SKILL.md");
        let Ok(raw) = std::fs::read_to_string(&skill_file) else {
            continue;
        };
        let (data, body) = parse_frontmatter(&raw);
        let dir_name = dir
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = text_field(&data, &["name"])
            .filter(|text| !text.is_empty())
            .unwrap_or(dir_name);
        let description = text_field(&data, &["description"]).unwrap_or_default();
        let mode = normalize_mode(
            text_field(&data, &["od", "mode"]).as_deref(),
            &body,
            &description,
        );
        let surface = normalize_surface(text_field(&data, &["od", "surface"]).as_deref(), mode);
        let platform = normalize_platform(
            text_field(&data, &["od", "platform"]).as_deref(),
            mode,
            &body,
            &description,
        );
        let scenario = normalize_scenario(
            text_field(&data, &["od", "scenario"]).as_deref(),
            &body,
            &description,
        );
        let triggers = field(&data, &["triggers"])
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        out.push(SkillInfo {
            id: id.clone(),
            name: id,
            description,
            triggers,
            mode: mode.to_string(),
            surface: surface.to_string(),
            source: source.to_string(),
            craft_requires: normalize_craft_requires(field(&data, &["od", "craft", "requires"])),
            platform,
            scenario,
            category: normalize_category(text_field(&data, &["od", "category"]).as_deref()),
            preview_type: text_field(&data, &["od", "preview", "type"])
                .unwrap_or_else(|| "html".to_string()),
            has_body: !body.trim().is_empty(),
            featured: normalize_featured(field(&data, &["od", "featured"])),
        });
    }
    out
}

/// 扫多个根目录：第一个是用户目录，其余内置；同 id 先到先得。
pub fn scan_skills(roots: &[PathBuf]) -> Vec<SkillInfo> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        // 我们的根只有内置目录（assets-vendor/skills），因此 source 恒为 built-in；
        // 上游的第一个根是「用户目录」，那也是它自己的用户目录，不是我们的。
        // 我们的根只有内置目录（assets-vendor/skills）；用户本机技能不参与。
        let _ = index;
        let source = "built-in";
        for skill in scan_root(root, source) {
            if !seen.insert(skill.id.clone()) {
                // 用户技能覆盖内置同名技能：先扫到的赢。
                continue;
            }
            out.push(skill);
        }
    }
    // 上游就是这个排序：featured 小的在前，未标注的排在后面；
    // 因为 sort_by 是稳定排序，同优先级会保持扫描顺序（这正是上游的行为）。
    out.sort_by(|left, right| {
        let key = |value: Option<f64>| value.unwrap_or(f64::INFINITY);
        key(left.featured)
            .partial_cmp(&key(right.featured))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// 上游 `normalizeFeatured`：把 `od.featured` 收敛成数字优先级，
/// 缺省或认不出的都归 null（这样未标注的技能会排在已标注之后）。
fn normalize_featured(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// 默认技能根目录：`$OD_SKILL_ROOTS`（分号/冒号分隔），否则**应用内置**的
/// `assets-vendor/skills`。
///
/// 这里曾经指向 `~/.pi/agent/skills`——那是**用户本机装有哪个 agent** 的技能，
/// 与应用内置目录完全是两件事。回放把这条抓了出来（录制里的技能是内置目录的
/// `motion-design` 等，我们却列了用户自己的技能）。
pub fn default_roots() -> Vec<PathBuf> {
    if let Ok(raw) = std::env::var("OD_SKILL_ROOTS") {
        let roots: Vec<PathBuf> = raw
            .split([';', ':'])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(PathBuf::from)
            .collect();
        if !roots.is_empty() {
            return roots;
        }
    }
    vec![crate::paths::asset("assets-vendor/skills")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/skills")
            .join(name)
    }

    fn roots() -> Vec<PathBuf> {
        vec![fixture("user"), fixture("builtin")]
    }

    #[test]
    fn scans_real_skill_files() {
        let skills = scan_skills(&roots());
        let coreutils = skills
            .iter()
            .find(|skill| skill.id == "coreutils")
            .expect("coreutils");
        assert_eq!(coreutils.source, "built-in");
        assert!(coreutils.has_body);
        assert!(!coreutils.description.is_empty());
        // 描述里没有图片/视频/幻灯片关键词 → prototype。
        assert_eq!(coreutils.mode, "prototype");
        assert_eq!(coreutils.surface, "web");
        assert_eq!(coreutils.platform.as_deref(), Some("desktop"));
    }

    #[test]
    fn user_skill_shadows_builtin_with_same_id() {
        let skills = scan_skills(&roots());
        let duplicates = skills.iter().filter(|skill| skill.id == "shared").count();
        assert_eq!(duplicates, 1, "同 id 只能出现一次");
        let shared = skills
            .iter()
            .find(|skill| skill.id == "shared")
            .expect("shared");
        assert_eq!(shared.source, "built-in");
        assert_eq!(shared.description, "user copy");
    }

    #[test]
    fn od_fields_drive_mode_surface_scenario_and_category() {
        let skills = scan_skills(&roots());
        let deck = skills
            .iter()
            .find(|skill| skill.id == "deck-skill")
            .expect("deck");
        assert_eq!(deck.mode, "deck");
        assert_eq!(deck.surface, "web");
        assert_eq!(deck.scenario, "marketing");
        assert_eq!(deck.category.as_deref(), Some("presentations"));
        assert_eq!(deck.craft_requires, vec!["deck-craft".to_string()]);
        // deck 不是 prototype，因此平台为 null。
        assert_eq!(deck.platform, None);
    }

    #[test]
    fn image_mode_pulls_surface_with_it() {
        let skills = scan_skills(&roots());
        let image = skills
            .iter()
            .find(|skill| skill.id == "image-skill")
            .expect("image");
        assert_eq!(image.mode, "image");
        assert_eq!(image.surface, "image", "未写 surface 时跟随 mode");
    }

    #[test]
    fn frontmatter_parse_tolerates_missing_and_broken_blocks() {
        let (data, body) = parse_frontmatter("no frontmatter here");
        assert_eq!(data, Value::Object(serde_json::Map::new()));
        assert_eq!(body, "no frontmatter here");

        let (data, body) = parse_frontmatter("---\nname: [unclosed\n---\nBODY");
        assert_eq!(
            data,
            Value::Object(serde_json::Map::new()),
            "坏 YAML 退化为空对象"
        );
        assert_eq!(body, "BODY\n");
    }

    #[test]
    fn missing_root_is_not_an_error() {
        assert!(scan_skills(&[fixture("does-not-exist")]).is_empty());
    }
}
