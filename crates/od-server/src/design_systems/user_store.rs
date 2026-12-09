//! 用户设计系统的磁盘存储。
//!
//! 上游 `design-systems/index.ts` 的 `createUserDesignSystem` /
//! `linkUserDesignSystemProject` / `deleteUserDesignSystem` 的本地等价物：
//! 每个设计系统一个目录 `<root>/<slug>/`，内含 `DESIGN.md` 与 `metadata.json`。
//!
//! 这里只负责“写文件 + 占目录 + 读回 metadata”，不拼提示词，也不碰 sqlite；
//! 业务顺序由 `design_system_copy` 保持与上游一致。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// 新建成功后返回的目录信息。
pub struct CreatedUserDesignSystem {
    /// 完整 id（`user:<目录名>`）。
    pub id: String,
    /// 目录名（不含 `user:` 前缀）。
    pub dir_id: String,
    /// 目录绝对/相对路径（来自传入 root）。
    pub dir: PathBuf,
}

/// 把标题压成目录名：去掉变音、转小写、非字母数字转 `-`、截 64。
///
/// 对应上游 `slugify`。Rust 没有内置 NFKD，这里用常见 Latin 折叠表覆盖
/// 重音字符；CJK 之类非 ASCII 字符与上游一样最终被过滤，空结果回落到
/// `design-system`。
pub fn slugify(raw: &str) -> String {
    let mut folded = String::new();
    for character in raw.chars() {
        if let Some(replacement) = fold_latin(character) {
            folded.push(replacement);
        }
    }
    let ascii = folded
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let trimmed = ascii.trim_matches('-').to_string();
    let truncated: String = trimmed.chars().take(64).collect();
    if truncated.is_empty() {
        "design-system".to_string()
    } else {
        truncated
    }
}

/// 常见 Latin 重音折叠（NFKD + 去组合符的最小子集）。
fn fold_latin(character: char) -> Option<char> {
    // 组合用变音符号：上游 normalize('NFKD') 后会被 `[\u0300-\u036f]` 删除。
    if ('\u{0300}'..='\u{036f}').contains(&character) {
        return None;
    }
    let lower = character.to_lowercase().next().unwrap_or(character);
    if lower.is_ascii() {
        return Some(lower);
    }
    let folded = match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'æ' => 'a',
        'œ' => 'o',
        'ß' => 's',
        _ => return None,
    };
    Some(folded)
}

/// 归一标题：trim + 连续空白压成一个空格；空则 `Untitled Design System`。
pub fn normalize_title(raw: Option<&str>) -> String {
    let title = raw
        .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    if title.is_empty() {
        "Untitled Design System".to_string()
    } else {
        title
    }
}

/// 按 UTF-16 码元截断，对齐 JS `String.prototype.slice`（emoji 不会截半个）。
pub fn truncate_utf16(value: &str, limit: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for character in value.chars() {
        let width = character.len_utf16();
        if used + width > limit {
            break;
        }
        used += width;
        out.push(character);
    }
    out
}

/// 当前时间：ISO-8601 UTC，毫秒精度（对齐 JS `toISOString`）。
pub fn iso_now() -> String {
    iso_from(SystemTime::now())
}

/// 把系统时间转成 `YYYY-MM-DDTHH:MM:SS.mmmZ`。
pub fn iso_from(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_millis = duration.as_millis() as u64;
    let seconds = total_millis / 1_000;
    let millis = total_millis % 1_000;
    let days = (seconds / 86_400) as i64;
    let second_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        second_of_day / 3_600,
        (second_of_day % 3_600) / 60,
        second_of_day % 60,
    )
}

/// Howard Hinnant 的 `civil_from_days`：把 1970-01-01 起的天数转成年月日。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (
        if month <= 2 { year + 1 } else { year },
        month,
        day,
    )
}

/// 在 root 下占一个唯一目录；冲突时追加 `-2`、`-3`。
///
/// 用 `create_dir` 而不是“先查再建”，并发创建同名系统时不会互相覆盖。
pub fn reserve_directory(root: &Path, title: &str) -> std::io::Result<CreatedUserDesignSystem> {
    std::fs::create_dir_all(root)?;
    let base = slugify(title);
    let mut candidate = base.clone();
    let mut index = 2;
    loop {
        let dir = root.join(&candidate);
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                return Ok(CreatedUserDesignSystem {
                    id: format!("user:{candidate}"),
                    dir_id: candidate,
                    dir,
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                candidate = format!("{base}-{index}");
                index += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// 写 `DESIGN.md`（正文由调用方按上游模板生成）。
pub fn write_design_md(dir: &Path, body: &str) -> std::io::Result<()> {
    std::fs::write(dir.join("DESIGN.md"), body)
}

/// 写 `metadata.json`：两空格缩进 + 末尾换行，与上游 `writeUserMetadata` 一致。
pub fn write_metadata(root: &Path, dir_id: &str, metadata: &Value) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(metadata)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    std::fs::write(root.join(dir_id).join("metadata.json"), format!("{text}\n"))
}

/// 读 `metadata.json`；缺失或非法时返回空对象（上游 `readUserMetadata` 的宽松语义）。
pub fn read_metadata(root: &Path, dir_id: &str) -> Value {
    std::fs::read_to_string(root.join(dir_id).join("metadata.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// 把设计系统绑定到项目：保留已有字段，只覆盖 `projectId`。
pub fn link_project(
    root: &Path,
    dir_id: &str,
    project_id: &str,
) -> Result<(), std::io::Error> {
    let mut metadata = read_metadata(root, dir_id)
        .as_object()
        .cloned()
        .unwrap_or_default();
    metadata.insert("projectId".to_string(), json!(project_id));
    write_metadata(root, dir_id, &Value::Object(metadata))
}

/// 回滚：删掉整个设计系统目录。目录不存在视为成功。
pub fn remove(root: &Path, dir_id: &str) -> std::io::Result<()> {
    match std::fs::remove_dir_all(root.join(dir_id)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_matches_upstream_examples() {
        assert_eq!(slugify("Landing Experiment Design System"), "landing-experiment-design-system");
        assert_eq!(slugify("Café Ölçü"), "cafe-olcu");
        assert_eq!(slugify("中文标题"), "design-system");
        assert_eq!(slugify("  --  "), "design-system");
        assert_eq!(slugify(&"x".repeat(100)).len(), 64);
    }

    #[test]
    fn title_collapses_whitespace() {
        assert_eq!(normalize_title(Some("  A   B  ")), "A B");
        assert_eq!(normalize_title(Some("   ")), "Untitled Design System");
    }

    #[test]
    fn utf16_truncation_keeps_emoji_whole() {
        assert_eq!(truncate_utf16("ab😀cd", 3), "ab");
        assert_eq!(truncate_utf16("ab😀cd", 4), "ab😀");
    }

    #[test]
    fn iso_time_has_millisecond_utc_shape() {
        let time = UNIX_EPOCH + std::time::Duration::from_millis(1_704_067_199_123);
        assert_eq!(iso_from(time), "2023-12-31T23:59:59.123Z");
    }

    #[test]
    fn reserve_appends_suffix_on_collision() {
        let root = std::env::temp_dir().join("od-user-ds-reserve");
        let _ = std::fs::remove_dir_all(&root);
        let first = reserve_directory(&root, "Landing").expect("第一个");
        let second = reserve_directory(&root, "Landing").expect("第二个");
        assert_eq!(first.id, "user:landing");
        assert_eq!(second.id, "user:landing-2");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_keeps_existing_metadata_and_adds_project() {
        let root = std::env::temp_dir().join("od-user-ds-link");
        let _ = std::fs::remove_dir_all(&root);
        let created = reserve_directory(&root, "Sys").expect("目录");
        write_metadata(
            &root,
            &created.dir_id,
            &json!({ "title": "Sys", "status": "draft" }),
        )
        .expect("写 metadata");
        link_project(&root, &created.dir_id, "p1").expect("绑定");
        let metadata = read_metadata(&root, &created.dir_id);
        assert_eq!(metadata["title"], "Sys");
        assert_eq!(metadata["projectId"], "p1");
        let _ = std::fs::remove_dir_all(&root);
    }
}
