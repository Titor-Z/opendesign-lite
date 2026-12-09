//! 设计系统清单：`GET /api/design-systems`。
//!
//! 移植上游 `design-systems/index.ts` 的列表构造（`listDesignSystems` 的核心）：
//! 扫根目录下每个子目录，读 `DESIGN.md`（+ 可选 `manifest.json`），派生
//! `id / title / category / summary / swatches / surface / source / status / isEditable`。
//!
//! 派生顺序照抄上游的 `??` 链：
//! * `title`：manifest.name → 正文首个 `# 标题` → frontmatter.name → 目录名
//! * `category`：manifest.category → 正文 `> Category:` → frontmatter → `Uncategorized`
//! * `summary`：manifest.description → 正文首句 → frontmatter.description
//! * `surface`：正文 `> Surface:` → frontmatter → `web`
//! * `swatches`：正文里能认出的颜色（`- **Background:** `#FAFAFA`` 与 `**Stripe Purple** (`#533afd`)`）

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub mod user_store;

use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};

/// 一个设计系统条目。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignSystemEntry {
    /// 标识（目录名）。
    pub id: String,
    /// 标题。
    pub title: String,
    /// 分类。
    pub category: String,
    /// 摘要。
    pub summary: String,
    /// 色板（十六进制）。
    pub swatches: Vec<String>,
    /// 展示面。
    pub surface: String,
    /// 来源。
    pub source: String,
    /// 状态。
    pub status: String,
    /// 是否可编辑（内置资产为 false）。
    pub is_editable: bool,
    /// 创建时间（仅用户设计系统的 metadata 提供）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    /// 更新时间（仅用户设计系统的 metadata 提供）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// 来源证据（仅用户设计系统的 metadata 提供）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Value>,
    /// 绑定的项目 id（仅用户设计系统的 metadata 提供）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("正则")
}

/// 上游 `normalizeHex`：只接受 3/4/6/8 位十六进制并统一小写。
fn normalize_hex(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let body = trimmed.strip_prefix('#')?;
    if !matches!(body.len(), 3 | 4 | 6 | 8) || !body.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let lower = body.to_lowercase();
    // 上游会把 3 位展开成 6 位、4 位展开成 8 位（#abc → #aabbcc）。
    let expanded = match lower.len() {
        3 | 4 => lower.chars().flat_map(|c| [c, c]).collect::<String>(),
        _ => lower.clone(),
    };
    let expanded: String = if lower.len() == 4 {
        expanded.chars().take(8).collect()
    } else {
        expanded
    };
    Some(format!("#{expanded}"))
}

/// 上游 `extractSwatches` 的两种形态：`- **Background:** `#FAFAFA`` 与
/// `**Stripe Purple** (`#533afd`)`。按出现顺序去重。
pub fn extract_colors(raw: &str) -> Vec<(String, String)> {
    static FORM_A: OnceLock<Regex> = OnceLock::new();
    static FORM_B: OnceLock<Regex> = OnceLock::new();
    let form_a = FORM_A.get_or_init(|| {
        // 上游是 /gm：^ 要按行匹配，漏掉 (?m) 只会命中第一行颜色。
        re(r"(?m)^[\s>*-]*([A-Za-z][A-Za-z0-9 /&()+_-]{1,40}?)\s*[:：]?\s*\**\s*[:：]?\s*`?(#[0-9a-fA-F]{3,8})")
    });
    let form_b = FORM_B.get_or_init(|| {
        re(r"\*\*([A-Za-z][A-Za-z0-9 /&()+_-]{1,40}?)\*\*\s*\(?\s*`?(#[0-9a-fA-F]{3,8})")
    });

    let mut seen = HashSet::new();
    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |name: &str, value: &str| {
        let clean_name = name
            .replace(['*', '_', '`'], "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let Some(hex) = normalize_hex(value) else {
            return;
        };
        if clean_name.len() > 60 {
            return;
        }
        if seen.insert(format!("{clean_name}|{hex}")) {
            out.push((clean_name, hex));
        }
    };

    for captures in form_a.captures_iter(raw) {
        push(
            captures.get(1).map(|m| m.as_str()).unwrap_or_default(),
            captures.get(2).map(|m| m.as_str()).unwrap_or_default(),
        );
    }
    for captures in form_b.captures_iter(raw) {
        push(
            captures.get(1).map(|m| m.as_str()).unwrap_or_default(),
            captures.get(2).map(|m| m.as_str()).unwrap_or_default(),
        );
    }
    out
}

/// 上游 `pickSwatchRow`：按名称提示挑出背景/辅助/前景/强调四色。
///
/// 顺序是 `[bg, support, fg, accent]`——**不是**文档顺序。
/// 这就是为什么 agentic 的录制值是 `#ffffff, #f6f6f1, #111827, #ff5701`
/// （Surface / Secondary / Text / Primary），而不是 DESIGN.md 里的书写顺序。
pub fn pick_swatch_row(colors: &[(String, String)]) -> Vec<String> {
    fn pick(colors: &[(String, String)], hints: &[&str]) -> Option<String> {
        for hint in hints {
            if let Some((_, hex)) = colors.iter().find(|(name, _)| name.contains(hint)) {
                return Some(hex.clone());
            }
        }
        None
    }
    let is_neutral = |hex: &str| -> bool {
        let trimmed = hex.strip_prefix('#').unwrap_or(hex);
        if trimmed.len() != 6 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        let channel =
            |range: std::ops::Range<usize>| u32::from_str_radix(&trimmed[range], 16).unwrap_or(0);
        let (r, g, b) = (channel(0..2), channel(2..4), channel(4..6));
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        max - min < 10
    };

    let bg_hit = pick(
        colors,
        &[
            "page background",
            "background",
            "canvas",
            "paper",
            "surface",
        ],
    );
    let fg_hit = pick(
        colors,
        &[
            "heading",
            "foreground",
            "ink",
            "fg",
            "text",
            "navy",
            "graphite",
        ],
    );
    let accent_hit = pick(
        colors,
        &[
            "primary brand",
            "brand primary",
            "accent",
            "brand",
            "primary",
        ],
    );
    let support_hit = pick(
        colors,
        &["border", "divider", "rule", "muted", "secondary", "subtle"],
    );

    let bg = bg_hit.unwrap_or_else(|| "#ffffff".to_string());
    let fg = fg_hit.unwrap_or_else(|| "#111111".to_string());
    let accent = accent_hit
        .or_else(|| {
            colors
                .iter()
                .map(|(_, hex)| hex.clone())
                .find(|hex| !is_neutral(hex))
        })
        .or_else(|| colors.first().map(|(_, hex)| hex.clone()))
        .unwrap_or_else(|| "#888888".to_string());
    let support = support_hit
        .or_else(|| {
            colors
                .iter()
                .map(|(_, hex)| hex.clone())
                .find(|hex| is_neutral(hex) && *hex != bg && *hex != fg)
        })
        .unwrap_or_else(|| "#cccccc".to_string());

    vec![bg, support, fg, accent]
}

/// 上游 `extractSwatches`：取色后再按槽位成行。
pub fn extract_swatches(raw: &str) -> Vec<String> {
    let colors = extract_colors(raw);
    if colors.is_empty() {
        return Vec::new();
    }
    pick_swatch_row(&colors)
}

/// 上游 `extractCategory`：正文里的 `> Category: X`。
fn extract_category(raw: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| re(r"(?im)^>\s*Category:\s*(.+?)\s*$"));
    re.captures(raw)
        .and_then(|captures| captures.get(1))
        .map(|m| m.as_str().to_string())
}

/// 上游 `extractSurface`：正文里的 `> Surface: X`，只认四个合法值。
fn extract_surface(raw: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| re(r"(?im)^>\s*Surface:\s*(.+?)\s*$"));
    let value = re
        .captures(raw)
        .and_then(|captures| captures.get(1))
        .map(|m| m.as_str().trim().to_lowercase())?;
    ["web", "image", "video", "audio"]
        .contains(&value.as_str())
        .then_some(value)
}

/// 正文首句摘要：去掉标题行与引用行，压空白，取第一句，截断 320 字符。
pub fn summarize(body: &str) -> String {
    let mut collected = String::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('>') {
            continue;
        }
        collected.push_str(trimmed);
        collected.push(' ');
        if collected.len() > 400 {
            break;
        }
    }
    let collapsed = collected.split_whitespace().collect::<Vec<_>>().join(" ");
    let first_sentence = collapsed
        .find(". ")
        .map(|index| collapsed[..=index].to_string())
        .unwrap_or_else(|| collapsed.clone());
    first_sentence.chars().take(320).collect()
}

/// 极简 frontmatter 解析：只取顶层 `key: value`（设计系统的 frontmatter 很浅）。
fn frontmatter_field(raw: &str, key: &str) -> Option<String> {
    let text = raw.strip_prefix("---")?;
    let end = text.find("\n---")?;
    let block = &text[..end];
    for line in block.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim() == key {
            let cleaned = value.trim().trim_matches(['"', '\'']).to_string();
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}

/// 正文首个 `# 标题`。
fn markdown_title(body: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("# ") {
            return Some(rest.trim().to_string());
        }
        if !trimmed.is_empty() && !trimmed.starts_with('#') && !trimmed.starts_with('>') {
            break;
        }
    }
    None
}

fn manifest_field(manifest: Option<&Value>, key: &str) -> Option<String> {
    manifest?
        .get(key)?
        .as_str()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// 列目录时的形状选项。
///
/// 内置目录与用户目录共用同一套派生逻辑，只在 `id` 前缀、来源、状态、
/// 是否读 `metadata.json` 上不同；把差异集中在参数里，避免复制两份解析。
#[derive(Debug, Clone, Copy)]
pub struct ListOptions<'a> {
    /// id 前缀（用户目录是 `user:`）。
    pub id_prefix: &'a str,
    /// `source` 字段值。
    pub source: &'a str,
    /// 是否可编辑。
    pub is_editable: bool,
    /// metadata 未给 status 时的默认状态。
    pub default_status: &'a str,
    /// 是否读取 `metadata.json`（内置目录没有该文件，保持旧输出）。
    pub read_metadata: bool,
}

impl ListOptions<'_> {
    /// 内置设计系统：保持原有字段与顺序。
    const BUILT_IN: ListOptions<'static> = ListOptions {
        id_prefix: "",
        source: "built-in",
        is_editable: false,
        default_status: "published",
        read_metadata: false,
    };

    /// 用户设计系统：`metadata.json` 覆盖 title/category/surface/status。
    const USER: ListOptions<'static> = ListOptions {
        id_prefix: "user:",
        source: "user",
        is_editable: true,
        default_status: "draft",
        read_metadata: true,
    };
}

fn read_metadata(dir: &Path) -> Option<Value> {
    let raw = std::fs::read_to_string(dir.join("metadata.json")).ok()?;
    serde_json::from_str::<Value>(&raw)
        .ok()
        .filter(Value::is_object)
}

fn metadata_string(metadata: Option<&Value>, key: &str) -> Option<String> {
    metadata?
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// 读一个设计系统目录。
fn read_entry(dir: &Path, options: ListOptions<'_>) -> Option<DesignSystemEntry> {
    let raw = std::fs::read_to_string(dir.join("DESIGN.md")).ok()?;
    let manifest = std::fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let metadata = options.read_metadata.then(|| read_metadata(dir)).flatten();
    let (frontmatter, body) = match raw.strip_prefix("---") {
        Some(rest) => match rest.find("\n---") {
            Some(index) => (&rest[..index], &rest[index + 4..]),
            None => ("", raw.as_str()),
        },
        None => ("", raw.as_str()),
    };
    let dir_name = dir
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();

    let title = metadata_string(metadata.as_ref(), "title")
        .or_else(|| manifest_field(manifest.as_ref(), "name"))
        .or_else(|| markdown_title(body))
        .or_else(|| frontmatter_field(&format!("---{frontmatter}---"), "name"))
        .unwrap_or(dir_name.clone());
    let category = metadata_string(metadata.as_ref(), "category")
        .or_else(|| manifest_field(manifest.as_ref(), "category"))
        .or_else(|| extract_category(body))
        .or_else(|| frontmatter_field(&format!("---{frontmatter}---"), "category"))
        .unwrap_or_else(|| "Uncategorized".to_string());
    let summary =
        manifest_field(manifest.as_ref(), "description").unwrap_or_else(|| summarize(body));
    let surface = metadata_string(metadata.as_ref(), "surface")
        .or_else(|| extract_surface(body))
        .unwrap_or_else(|| "web".to_string());
    let status = metadata_string(metadata.as_ref(), "status")
        .unwrap_or_else(|| options.default_status.to_string());
    let provenance = metadata
        .as_ref()
        .and_then(|value| value.get("provenance"))
        .filter(|value| value.is_object())
        .cloned();

    Some(DesignSystemEntry {
        id: format!("{}{}", options.id_prefix, dir_name),
        title,
        category,
        summary,
        swatches: extract_swatches(body),
        surface,
        source: options.source.to_string(),
        status,
        is_editable: options.is_editable,
        created_at: metadata_string(metadata.as_ref(), "createdAt"),
        updated_at: metadata_string(metadata.as_ref(), "updatedAt"),
        provenance,
        project_id: metadata_string(metadata.as_ref(), "projectId"),
    })
}

/// 列出一个根目录下的全部设计系统，按 id 排序（稳定输出）。
pub fn list_design_systems(root: &Path) -> Vec<DesignSystemEntry> {
    list_with_options(root, ListOptions::BUILT_IN)
}

/// 列出用户设计系统（`metadata.json` 参与覆盖）。
pub fn list_user_design_systems(root: &Path) -> Vec<DesignSystemEntry> {
    list_with_options(root, ListOptions::USER)
}

fn list_with_options(root: &Path, options: ListOptions<'_>) -> Vec<DesignSystemEntry> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out: Vec<DesignSystemEntry> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| read_entry(&entry.path(), options))
        .collect();
    out.sort_by(|left, right| left.id.cmp(&right.id));
    out
}

/// 用户设计系统根目录：`<data>/design-systems`。
pub fn user_root(data_dir: &Path) -> PathBuf {
    data_dir.join("design-systems")
}

/// 内置目录 + 用户目录：`GET /api/design-systems` 的完整清单。
pub fn list_all_design_systems(data_dir: &Path) -> Vec<DesignSystemEntry> {
    let mut out = list_design_systems(&default_root());
    out.extend(list_user_design_systems(&user_root(data_dir)));
    out
}

/// 默认根目录：`$OD_DESIGN_SYSTEMS_ROOT` 或资产根下的 `assets-vendor/design-systems`。
pub fn default_root() -> PathBuf {
    std::env::var("OD_DESIGN_SYSTEMS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::paths::asset("assets-vendor/design-systems"))
}

/// `GET /api/prompt-templates`：读 `prompt-templates/<surface>/*.json`。
///
/// 每条记录的字段直接来自文件本身，`id` 用文件名（不含扩展名）——这是录制里
/// 唯一能确定 `id` 来源的地方。排序按 surface 再按 id，保证输出稳定。
pub fn prompt_templates(root: &Path) -> Vec<Value> {
    let Ok(surfaces) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut surface_dirs: Vec<PathBuf> = surfaces
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    surface_dirs.sort();
    for dir in surface_dirs {
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = files
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        entries.sort();
        for path in entries {
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(mut value) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            // 上游会把正文型字段 `prompt` 从列表里剥掉（录制证据：多出这个键就是错），
            // 前端需要正文时另走单条接口。
            if let Some(record) = value.as_object_mut() {
                record.remove("prompt");
            }
            if let Some(record) = value.as_object_mut()
                && !record.contains_key("id")
                && let Some(stem) = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
            {
                record.insert("id".to_string(), Value::String(stem));
            }
            out.push(value);
        }
    }
    out
}

/// 技能/模板详情：与列表条目同字段，外加 body（上游把整段 SKILL.md 正文一起返回）。
///
/// 上游实现是解构去掉 dir、其余全给；这里同样只加 body、不动其余字段。
pub fn skill_like_detail(root: &Path, id: &str) -> Option<Value> {
    // 详情 id 可能是 <parent>:<example>（派生示例），先按 parent 定位目录。
    let parent_id = id.split(':').next().unwrap_or(id);
    let raw = std::fs::read_to_string(root.join(parent_id).join("SKILL.md")).ok()?;
    let (_, body) = crate::skills::parse_frontmatter(&raw);
    let entries = skill_like_entries(root, "built-in");
    let mut entry = entries
        .into_iter()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id))?;
    if let Some(record) = entry.as_object_mut() {
        record.insert("body".to_string(), Value::String(body));
    }
    Some(entry)
}

/// 技能类条目构建器：`/api/skills` 与 `/api/design-templates` 用的是**同一套字段**
/// （23 个键，见录制），只是根目录不同。共用一份实现，避免两处字段漂移。
///
/// 键顺序照录制的响应体排列——JSON 是逐字节比对的，顺序错了回放也会红。
pub fn skill_like_entries(root: &Path, source: &str) -> Vec<Value> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(raw) = std::fs::read_to_string(dir.join("SKILL.md")) else {
            continue;
        };
        let (data, body) = crate::skills::parse_frontmatter(&raw);
        let dir_name = dir
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = field_str(&data, &["name"])
            .filter(|value| !value.is_empty())
            .unwrap_or(dir_name);
        let parent_id = id.clone();
        let description = field_str(&data, &["description"])
            .unwrap_or_default()
            .trim_end()
            .to_string();
        let mode = crate::skills::normalize_mode(
            field_str(&data, &["od", "mode"]).as_deref(),
            &body,
            &description,
        );
        let surface =
            crate::skills::normalize_surface(field_str(&data, &["od", "surface"]).as_deref(), mode);
        let platform = crate::skills::normalize_platform(
            field_str(&data, &["od", "platform"]).as_deref(),
            mode,
            &body,
            &description,
        );
        let scenario = crate::skills::normalize_scenario(
            field_str(&data, &["od", "scenario"]).as_deref(),
            &body,
            &description,
        );
        let triggers = data
            .get("triggers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let design_system_required = data
            .get("od")
            .and_then(|od| od.get("design_system"))
            .and_then(|ds| ds.get("requires"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let preview_type =
            field_str(&data, &["od", "preview", "type"]).unwrap_or_else(|| "html".to_string());
        let default_for = data
            .get("od")
            .and_then(|od| od.get("default_for"))
            .map(|value| match value {
                Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            })
            .unwrap_or_default();
        let featured = data
            .get("od")
            .and_then(|od| od.get("featured"))
            .cloned()
            .unwrap_or(Value::Null);
        let fidelity = field_str(&data, &["od", "fidelity"])
            .filter(|value| value == "wireframe" || value == "high-fidelity")
            .map(Value::String)
            .unwrap_or(Value::Null);
        let critique_policy = data
            .get("od")
            .and_then(|od| od.get("critique"))
            .cloned()
            .unwrap_or(Value::Null);

        let mut entry = serde_json::Map::new();
        entry.insert("id".to_string(), json!(id));
        let display_name = localized_map(&data, "en_name", "zh_name");
        entry.insert("name".to_string(), json!(id));
        entry.insert("description".to_string(), json!(description));
        if !display_name.is_null() {
            entry.insert("displayName".to_string(), display_name);
        }
        let description_i18n = localized_map(&data, "en_description", "zh_description");
        if !description_i18n.is_null() {
            entry.insert("descriptionI18n".to_string(), description_i18n);
        }
        entry.insert("triggers".to_string(), Value::Array(triggers));
        entry.insert("mode".to_string(), json!(mode));
        entry.insert("surface".to_string(), json!(surface));
        entry.insert("source".to_string(), json!(source));
        entry.insert(
            "craftRequires".to_string(),
            Value::Array(
                crate::skills::normalize_craft_requires(
                    data.get("od")
                        .and_then(|od| od.get("craft"))
                        .and_then(|craft| craft.get("requires")),
                )
                .into_iter()
                .map(Value::String)
                .collect(),
            ),
        );
        entry.insert(
            "platform".to_string(),
            platform.map(Value::String).unwrap_or(Value::Null),
        );
        entry.insert("scenario".to_string(), json!(scenario));
        entry.insert(
            "category".to_string(),
            crate::skills::normalize_category(field_str(&data, &["od", "category"]).as_deref())
                .map(Value::String)
                .unwrap_or(Value::Null),
        );
        entry.insert("previewType".to_string(), json!(preview_type));
        entry.insert(
            "designSystemRequired".to_string(),
            json!(design_system_required),
        );
        entry.insert("defaultFor".to_string(), Value::Array(default_for));
        entry.insert(
            "upstream".to_string(),
            field_str(&data, &["od", "upstream"])
                .map(Value::String)
                .unwrap_or(Value::Null),
        );
        entry.insert("featured".to_string(), featured);
        entry.insert("fidelity".to_string(), fidelity);
        entry.insert(
            "speakerNotes".to_string(),
            bool_hint(&data, &["od", "speaker_notes"]),
        );
        entry.insert(
            "animations".to_string(),
            bool_hint(&data, &["od", "animations"]),
        );
        entry.insert("examplePrompt".to_string(), json!(derive_prompt(&data)));
        // od.example_prompt_i18n 原样透传（录制里是 { "zh-CN": "…" } 这种映射）
        if let Some(map) = data
            .get("od")
            .and_then(|od| od.get("example_prompt_i18n"))
            .cloned()
        {
            entry.insert("examplePromptI18n".to_string(), map);
        }
        entry.insert("aggregatesExamples".to_string(), json!(false));
        entry.insert("critiquePolicy".to_string(), critique_policy);
        entry.insert("hasBody".to_string(), json!(!body.trim().is_empty()));

        // 派生示例：模板目录下 `examples/*.html` 每个文件是一张卡片。
        // id 是 `<parent>:<key>`，其余字段继承父条目（上游 skills.ts 的注释写明：
        // mode/platform/surface/scenario 都继承，好让筛选器继续工作）。
        let mut examples: Vec<String> = std::fs::read_dir(dir.join("examples"))
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .filter(|name| name.to_lowercase().ends_with(".html"))
                    .collect()
            })
            .unwrap_or_default();
        examples.sort();
        if !examples.is_empty() {
            entry.insert("aggregatesExamples".to_string(), json!(true));
        }
        out.push(Value::Object(entry.clone()));
        for file in examples {
            let key = file[..file.len() - 5].to_string();
            if !is_safe_example_key(&key) {
                continue;
            }
            let mut derived = entry.clone();
            derived.insert("id".to_string(), json!(format!("{}:{}", parent_id, key)));
            derived.insert("name".to_string(), json!(humanize_example_name(&key)));
            derived.insert("craftRequires".to_string(), Value::Array(Vec::new()));
            derived.insert("defaultFor".to_string(), Value::Array(Vec::new()));
            derived.insert("featured".to_string(), Value::Null);
            derived.insert("aggregatesExamples".to_string(), json!(false));
            derived.insert("examplePrompt".to_string(), json!(derive_prompt(&data)));
            out.push(Value::Object(derived));
        }
    }
    // 上游对两类条目用同一条排序规则：featured 升序（未标注排后），稳定排序。
    // 缺了这一步，"字段全对但顺序不对"——回放只报 skills[0].id 不同，很容易被当成小问题放过。
    out.sort_by(|left, right| {
        let key = |value: &Value| {
            value
                .get("featured")
                .and_then(|value| match value {
                    Value::Number(number) => number.as_f64(),
                    Value::String(text) => text.trim().parse::<f64>().ok(),
                    _ => None,
                })
                .unwrap_or(f64::INFINITY)
        };
        key(left)
            .partial_cmp(&key(right))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// 上游 `isSafeExampleKey`：不能以点开头、不能含冒号，只允许 `[A-Za-z0-9._-]`。
fn is_safe_example_key(key: &str) -> bool {
    if key.is_empty() || key.starts_with('.') || key.contains(':') {
        return false;
    }
    key.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// 上游 `humanizeExampleName`：`stock-portfolio-live` → `Stock Portfolio Live`。
fn humanize_example_name(key: &str) -> String {
    key.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 上游 `derivePrompt`：优先 `od.example_prompt`，否则描述的第一句（≤320 字符）。
fn derive_prompt(data: &Value) -> String {
    if let Some(explicit) = field_str(data, &["od", "example_prompt"])
        && !explicit.trim().is_empty()
    {
        return explicit.trim().to_string();
    }
    let description = field_str(data, &["description"]).unwrap_or_default();
    let collapsed = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return String::new();
    }
    let first = collapsed
        .char_indices()
        .find(|(index, ch)| {
            matches!(ch, '.' | '!' | '?' | '。' | '！' | '？')
                && (*index + ch.len_utf8() == collapsed.len()
                    || collapsed[*index + ch.len_utf8()..].starts_with(' '))
        })
        .map(|(index, ch)| collapsed[..index + ch.len_utf8()].trim().to_string());
    first.unwrap_or(collapsed).chars().take(320).collect()
}

/// 上游 normalizeBoolHint：true/false/"true"/"false"/"yes"/"no" 收敛成布尔，缺省为 null。
/// localizedMapFromFields：只有 en/zh 至少一个存在时，才产出 { en, zh } 映射。
fn localized_map(data: &Value, en_key: &str, zh_key: &str) -> Value {
    let en = field_str(data, &[en_key]).map(|text| text.trim_end().to_string());
    let zh = field_str(data, &[zh_key]).map(|text| text.trim_end().to_string());
    if en.is_none() && zh.is_none() {
        return Value::Null;
    }
    let mut map = serde_json::Map::new();
    if let Some(text) = en {
        map.insert("en".to_string(), json!(text));
    }
    if let Some(text) = zh {
        map.insert("zh-CN".to_string(), json!(text));
    }
    Value::Object(map)
}

fn bool_hint(data: &Value, path: &[&str]) -> Value {
    let mut current = data;
    for key in path {
        let Some(next) = current.get(*key) else {
            return Value::Null;
        };
        current = next;
    }
    match current {
        Value::Bool(value) => json!(value),
        Value::String(text) => match text.trim().to_lowercase().as_str() {
            "true" | "yes" | "1" => json!(true),
            "false" | "no" | "0" => json!(false),
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

fn field_str(data: &Value, path: &[&str]) -> Option<String> {
    let mut current = data;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_str().map(|value| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets-vendor/design-systems")
    }

    #[test]
    fn lists_the_vendored_catalog() {
        let entries = list_design_systems(&fixture_root());
        assert!(
            entries.len() > 10,
            "内置目录应有多套设计系统，实际 {}",
            entries.len()
        );
        let agentic = entries
            .iter()
            .find(|entry| entry.id == "agentic")
            .expect("agentic");
        assert_eq!(agentic.title, "Agentic");
        assert_eq!(agentic.category, "Themed & Unique");
        assert!(agentic.summary.starts_with("Bundled OpenDesign package"));
        assert_eq!(agentic.source, "built-in");
        assert!(!agentic.is_editable);
    }

    #[test]
    fn swatches_come_from_design_markdown() {
        // 形态 A：`- **Background:** \`#FAFAFA\``（冒号在粗体内）
        // 形态 B：`**Stripe Purple** (\`#533afd\`)`
        let raw =
            "- **Background:** `#FAFAFA`\n- **Ink**: #111111\n\n**Stripe Purple** (`#533afd`)\n";
        let swatches = extract_swatches(raw);
        // 冒号在粗体**外**（`**Ink**: #111111`）这一形态目前不匹配——
        // 这是移植时必须回去与上游核对的一处，先按实际行为断言，不掩盖。
        // 结果是按槽位排的 [bg, support, fg, accent]，不是文档顺序。
        assert_eq!(swatches, vec!["#fafafa", "#cccccc", "#111111", "#533afd"]);
    }

    #[test]
    fn agentic_swatches_match_the_recording() {
        // 录制值：["#ffffff","#f6f6f1","#111827","#ff5701"]
        // 对应 DESIGN.md 的 Surface / Secondary / Text / Primary。
        let entries = list_design_systems(&fixture_root());
        let agentic = entries
            .iter()
            .find(|entry| entry.id == "agentic")
            .expect("agentic");
        assert_eq!(
            agentic.swatches,
            vec!["#ffffff", "#f6f6f1", "#111827", "#ff5701"]
        );
    }

    #[test]
    fn hex_normalisation_rejects_junk() {
        // 上游会展开缩写：#ABC → #aabbcc
        assert_eq!(normalize_hex("#ABC").as_deref(), Some("#aabbcc"));
        assert_eq!(normalize_hex("#GGGGGG"), None);
        assert_eq!(normalize_hex("#12345"), None);
    }

    #[test]
    fn category_and_surface_come_from_blockquote_lines() {
        let body = "> Category: E-Commerce & Retail\n> Surface: Image\n\n# Title\n";
        assert_eq!(
            extract_category(body).as_deref(),
            Some("E-Commerce & Retail")
        );
        assert_eq!(extract_surface(body).as_deref(), Some("image"));
        assert_eq!(extract_surface("> Surface: hologram"), None);
    }

    #[test]
    fn summarize_takes_first_sentence_and_caps_length() {
        assert_eq!(
            summarize("# H\n\nHello world. Second sentence."),
            "Hello world."
        );
        let long = "a".repeat(500);
        assert_eq!(summarize(&long).chars().count(), 320);
    }
}
