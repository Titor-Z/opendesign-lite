//! HTML 文件历史版本：磁盘存储格式 + `GET /api/projects/:id/files/*splat/versions` 的语义。
//!
//! 一比一移植上游 `apps/daemon/src/project-file-versions.ts` 的**读取面**：
//!
//! * 历史住在项目目录内的 `.file-versions/<key>/`，`key` 是 `sha256(fileName)` 的前 24 位十六进制；
//! * 目录里有 `manifest.json`（`schemaVersion: 2`、`currentVersionId`、`entries[]`）
//!   与每个版本一份 `NNNN-<uuid>.html` 内容文件；
//! * 清单缺失或字段非法一律按**空历史**处理，不抛错（上游 `readVersionManifestState` 的 ENOENT 分支）；
//! * `schemaVersion < 2` 的旧清单没有 `currentVersionId`，把最后一条当当前版本；
//! * 「当前版本」永远来自清单，不从 mtime 推断。
//!
//! 写入面只保留这一条路径需要的最小能力：**合成基线版本**。上游 `GET /versions`
//! 在「文件存在 + 历史为空 + 调用方可写」时会顺手创建 `Version 1`
//! （`ensureCurrentProjectFileVersion`）。这是刻意的：面板第一次打开时总要有东西看。
//! 这里照抄，并在调用点注释说明它是 GET 的写副作用。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// 历史版本根目录名（项目目录内，点开头，前端文件树会跳过）。
pub const VERSION_ROOT: &str = ".file-versions";
/// 清单文件名。
pub const VERSION_MANIFEST: &str = "manifest.json";

/// 十六进制小写 SHA-256。
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// 版本目录键：`sha256(fileName)` 的前 24 位十六进制。
///
/// 不用文件名本身做目录名，是因为相对路径里有 `/` 与大小写不敏感的文件系统差异；
/// 上游选的是同样的做法。
pub fn version_dir_key(file_name: &str) -> String {
    sha256_hex(file_name.as_bytes())[..24].to_string()
}

/// 路径里是否含有 `.file-versions` 段（任何层级都算）。
///
/// 该目录是内部实现，前端不该直接读；上游对这类路径一律 `404 FILE_NOT_FOUND`。
pub fn is_internal_version_path(name: &str) -> bool {
    name.replace('\\', "/")
        .split('/')
        .any(|segment| segment == VERSION_ROOT)
}

/// 版本条目：`manifest.entries[]` 的一行。
#[derive(Debug, Clone)]
pub struct VersionEntry {
    /// 版本标识（uuid）。
    pub id: String,
    /// 归属的相对文件名。
    pub file_name: String,
    /// 递增版本号（上游用 JS number，允许小数脏数据）。
    pub version: f64,
    /// 展示名，默认 `Version <n>`。
    pub label: String,
    /// 创建时间（毫秒）。
    pub created_at: f64,
    /// 来源：`ai` / `manual` / `restore` / `sync`。
    pub source: String,
    /// 关联提示词。
    pub prompt: Option<String>,
    /// 提示词来源。
    pub prompt_source: Option<String>,
    /// 还原自哪个版本。
    pub restore_from_version_id: Option<String>,
    /// 字节数。
    pub size: f64,
    /// MIME。
    pub mime: String,
    /// 文件类别。
    pub kind: String,
    /// 内容文件名（`NNNN-<id>.html`）。
    pub content_path: String,
    /// 内容摘要（sha256 十六进制）。
    pub content_digest: Option<String>,
    /// 父版本标识。
    pub parent_version_id: Option<String>,
    /// 内容血缘（原样透传，本地不做来源校验）。
    pub origin: Option<Value>,
}

/// 上游 `normalizeVersionNumber`：能转成有限数就用它，否则回退。
fn number_or(raw: Option<&Value>, fallback: f64) -> f64 {
    raw.and_then(Value::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

/// 把毫秒数 / 版本号写成 JSON 数字。
///
/// 整数值输出整数：`serde_json` 会把 `f64` 的 1 写成 `1.0`，而上游是 JS number，
/// 序列化结果是 `1`。差一个小数点就会让 replay 逐字节对不上。
pub fn number_value(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9.0e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// 上游 `normalizePrompt`：非字符串或空白一律当没有。
fn normalize_prompt(raw: Option<&Value>) -> Option<String> {
    raw.and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// 上游 `normalizeVersionId` / `normalizeContentDigest` 共用的「可选字符串」判定。
fn optional_text(raw: Option<&Value>, accept: impl Fn(&str) -> bool) -> Option<String> {
    raw.and_then(Value::as_str)
        .filter(|text| accept(text))
        .map(str::to_string)
}

/// 版本标识只允许 `[A-Za-z0-9_-]+`。
fn is_version_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

/// 内容摘要必须是 64 位小写十六进制。
fn is_content_digest(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
}

/// 上游 `normalizeContentPath`：非法时回退成 `<id>.html`。
fn content_path_or_default(raw: Option<&Value>, id: &str) -> String {
    let candidate = raw.and_then(Value::as_str).unwrap_or_default();
    let legal = candidate.ends_with(".html")
        && !candidate.contains("..")
        && candidate
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-');
    if legal {
        candidate.to_string()
    } else {
        format!("{id}.html")
    }
}

/// 上游 `inferVersionSource`：缺省按 `restore` > `manual` > `ai` 推断。
fn infer_source(raw: Option<&Value>, prompt_source: Option<&str>, restore_from: Option<&str>) -> String {
    if let Some(source) = raw.and_then(Value::as_str)
        && matches!(source, "ai" | "manual" | "restore" | "sync")
    {
        return source.to_string();
    }
    match (restore_from.is_some(), prompt_source) {
        (true, _) => "restore".to_string(),
        (false, Some("restore")) => "restore".to_string(),
        (false, Some("manual")) => "manual".to_string(),
        _ => "ai".to_string(),
    }
}

impl VersionEntry {
    /// 从清单行还原条目；标识非法时整条丢弃（上游 `normalizeManifestEntry` 返回 `null`）。
    fn from_manifest(raw: &Value, file_name: &str, index: usize) -> Option<Self> {
        let id = raw.get("id").and_then(Value::as_str)?;
        if !is_version_id(id) {
            return None;
        }
        let version = number_or(raw.get("version"), (index + 1) as f64);
        let prompt_source = optional_text(raw.get("promptSource"), |text| {
            matches!(text, "message" | "project" | "manual" | "restore")
        });
        let restore_from_version_id = optional_text(raw.get("restoreFromVersionId"), is_version_id);
        let content_digest = optional_text(raw.get("contentDigest"), is_content_digest);
        let parent_version_id = optional_text(raw.get("parentVersionId"), is_version_id);
        let origin = raw.get("origin").filter(|value| value.is_object()).cloned();
        let label = raw
            .get("label")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Version {version}"));
        Some(VersionEntry {
            id: id.to_string(),
            file_name: file_name.to_string(),
            version,
            label,
            created_at: number_or(raw.get("createdAt"), 0.0),
            source: infer_source(
                raw.get("source"),
                prompt_source.as_deref(),
                restore_from_version_id.as_deref(),
            ),
            prompt: normalize_prompt(raw.get("prompt")),
            prompt_source,
            restore_from_version_id,
            size: number_or(raw.get("size"), 0.0),
            mime: raw
                .get("mime")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| crate::files::mime_for(file_name).to_string()),
            kind: raw
                .get("kind")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| crate::files::kind_for(file_name).to_string()),
            content_path: content_path_or_default(raw.get("contentPath"), id),
            content_digest,
            parent_version_id,
            origin,
        })
    }

    /// 写回清单时用的对象。字段顺序与上游 `createProjectFileVersion` 构造的一致。
    fn to_manifest_value(&self) -> Value {
        let mut value = json!({
            "id": self.id,
            "fileName": self.file_name,
            "version": number_value(self.version),
            "label": self.label,
            "createdAt": number_value(self.created_at),
            "source": self.source,
            "prompt": self.prompt,
            "size": number_value(self.size),
            "mime": self.mime,
            "kind": self.kind,
            "contentPath": self.content_path,
        });
        if let Some(digest) = self.content_digest.as_deref() {
            value["contentDigest"] = json!(digest);
        }
        if let Some(prompt_source) = self.prompt_source.as_deref() {
            value["promptSource"] = json!(prompt_source);
        }
        if let Some(restore_from) = self.restore_from_version_id.as_deref() {
            value["restoreFromVersionId"] = json!(restore_from);
        }
        if let Some(parent) = self.parent_version_id.as_deref() {
            value["parentVersionId"] = json!(parent);
        }
        if let Some(origin) = self.origin.clone() {
            value["origin"] = origin;
        }
        value
    }

    /// 对外的 `ProjectFileVersion`。可选字段一律「有才出现」，不是 `null`。
    fn to_public(&self, current_version_id: Option<&str>) -> Value {
        let mut value = json!({
            "id": self.id,
            "fileName": self.file_name,
            "version": number_value(self.version),
            "label": self.label,
            "createdAt": number_value(self.created_at),
            "source": self.source,
            "prompt": self.prompt,
            "size": number_value(self.size),
            "mime": self.mime,
            "kind": self.kind,
            "current": current_version_id == Some(self.id.as_str()),
        });
        if let Some(prompt_source) = self.prompt_source.as_deref() {
            value["promptSource"] = json!(prompt_source);
        }
        if let Some(restore_from) = self.restore_from_version_id.as_deref() {
            value["restoreFromVersionId"] = json!(restore_from);
        }
        if let Some(digest) = self.content_digest.as_deref() {
            value["contentDigest"] = json!(digest);
        }
        if let Some(parent) = self.parent_version_id.as_deref() {
            value["parentVersionId"] = json!(parent);
        }
        if let Some(origin) = self.origin.clone() {
            value["origin"] = origin;
        }
        value
    }
}

/// 清单状态：条目 + 当前版本 + 删除标记。
#[derive(Debug, Clone, Default)]
pub struct VersionState {
    /// 全部条目，按清单顺序（旧的在前）。
    pub entries: Vec<VersionEntry>,
    /// 当前版本标识；`None` 表示没有当前版本。
    pub current_version_id: Option<String>,
    /// 删除时间（毫秒）；有值时下一次写入会先清空历史。
    pub deleted_at: Option<f64>,
}

impl VersionState {
    /// 解析清单。`schemaVersion < 2` 的旧格式把最后一条当当前版本。
    fn from_manifest(raw: &Value, file_name: &str) -> Self {
        let entries: Vec<VersionEntry> = raw
            .get("entries")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .enumerate()
                    .filter_map(|(index, row)| VersionEntry::from_manifest(row, file_name, index))
                    .collect()
            })
            .unwrap_or_default();
        let schema_version = number_or(raw.get("schemaVersion"), f64::NAN);
        let persisted_current = optional_text(raw.get("currentVersionId"), is_version_id);
        let current_version_id = if schema_version >= 2.0 {
            persisted_current.filter(|id| entries.iter().any(|entry| &entry.id == id))
        } else {
            entries.last().map(|entry| entry.id.clone())
        };
        let deleted_at = number_or(raw.get("deletedAt"), 0.0);
        VersionState {
            entries,
            current_version_id,
            deleted_at: (deleted_at > 0.0).then_some(deleted_at),
        }
    }

    /// 序列化成清单文件（上游 `writeVersionManifest`，缩进 2 空格）。
    fn to_manifest_value(&self, file_name: &str) -> Value {
        let mut manifest = json!({
            "schemaVersion": 2,
            "fileName": file_name,
            "currentVersionId": self.current_version_id,
            "entries": self.entries.iter().map(VersionEntry::to_manifest_value).collect::<Vec<_>>(),
        });
        if let Some(deleted_at) = self.deleted_at {
            manifest["deletedAt"] = number_value(deleted_at);
        }
        manifest
    }

    /// 对外的版本数组。
    pub fn to_public(&self) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|entry| entry.to_public(self.current_version_id.as_deref()))
                .collect(),
        )
    }

    /// 最新一条（上游用 `versions.at(-1)`）。
    pub fn latest(&self) -> Option<&VersionEntry> {
        self.entries.last()
    }
}

/// 某个文件的历史目录。
pub struct VersionStore {
    /// `.file-versions/<key>/` 的绝对路径。
    root: PathBuf,
}

impl VersionStore {
    /// 按项目目录与相对文件名定位历史目录。
    pub fn for_file(project_dir: &Path, file_name: &str) -> Self {
        VersionStore {
            root: project_dir
                .join(VERSION_ROOT)
                .join(version_dir_key(file_name)),
        }
    }

    /// 读清单；文件不存在或内容不是合法 JSON 都当空历史。
    pub fn read(&self, file_name: &str) -> VersionState {
        let Ok(text) = std::fs::read_to_string(self.root.join(VERSION_MANIFEST)) else {
            return VersionState::default();
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(raw) => VersionState::from_manifest(&raw, file_name),
            Err(_) => VersionState::default(),
        }
    }

    /// 写清单（自动建目录）。
    fn write(&self, file_name: &str, state: &VersionState) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        let manifest = state.to_manifest_value(file_name);
        let text = serde_json::to_string_pretty(&manifest)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::fs::write(self.root.join(VERSION_MANIFEST), text)
    }

    /// 读某个版本的内容文件。
    pub fn read_content(&self, entry: &VersionEntry) -> std::io::Result<String> {
        std::fs::read_to_string(self.root.join(&entry.content_path))
    }

    /// 合成基线版本：上游 `ensureCurrentProjectFileVersion` 的最小等价实现。
    ///
    /// 只有「历史为空且没有被标记删除」时才创建；已有历史时返回 `None`
    /// （当前内容是否等于当前版本不影响这里——调用点只在 `versions.is_empty()` 时才进）。
    pub fn ensure_baseline(&self, file_name: &str, content: &str) -> std::io::Result<Option<Value>> {
        let state = self.read(file_name);
        if !state.entries.is_empty() && state.deleted_at.is_none() {
            return Ok(None);
        }
        // 有删除标记时先清空目录，与上游 `rm + mkdir` 的做法一致。
        if state.deleted_at.is_some() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
        std::fs::create_dir_all(&self.root)?;
        let version = state
            .entries
            .iter()
            .fold(0.0_f64, |max, entry| max.max(entry.version))
            + 1.0;
        let id = uuid::Uuid::new_v4().to_string();
        let entry = VersionEntry {
            id: id.clone(),
            file_name: file_name.to_string(),
            version,
            label: format!("Version {version}"),
            created_at: now_millis(),
            source: "manual".to_string(),
            prompt: None,
            prompt_source: Some("manual".to_string()),
            restore_from_version_id: None,
            size: content.len() as f64,
            mime: crate::files::mime_for(file_name).to_string(),
            kind: crate::files::kind_for(file_name).to_string(),
            content_path: format!("{:04}-{id}.html", version as i64),
            content_digest: Some(sha256_hex(content.as_bytes())),
            parent_version_id: None,
            origin: None,
        };
        std::fs::write(self.root.join(&entry.content_path), content)?;
        let next = VersionState {
            entries: vec![entry.clone()],
            current_version_id: Some(id),
            deleted_at: None,
        };
        self.write(file_name, &next)?;
        Ok(Some(entry.to_public(next.current_version_id.as_deref())))
    }
}

/// 当前毫秒时间戳（上游 `Date.now()`）。
fn now_millis() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Node `Buffer` 的 JSON 序列化形状：`{"type":"Buffer","data":[<字节>]}`。
///
/// 上游这个端点的 `file` 直接来自 `readProjectFile`，里面是 Buffer，`res.json`
/// 会序列化成这个形状。前端只读其它字段，但形状必须一致。
pub fn buffer_value(bytes: &[u8]) -> Value {
    json!({ "type": "Buffer", "data": bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("od-versions-{tag}-{}", now_millis()));
        std::fs::create_dir_all(&dir).expect("临时项目目录");
        dir
    }

    #[test]
    fn missing_manifest_is_empty_history() {
        let dir = temp_project("empty");
        let store = VersionStore::for_file(&dir, "index.html");
        let state = store.read("index.html");
        assert!(state.entries.is_empty());
        assert_eq!(state.current_version_id, None);
    }

    #[test]
    fn baseline_is_created_once_and_becomes_current() {
        let dir = temp_project("baseline");
        let store = VersionStore::for_file(&dir, "index.html");
        let created = store
            .ensure_baseline("index.html", "<!DOCTYPE html>\n")
            .expect("写历史");
        let created = created.expect("首次应合成基线");
        assert_eq!(created["version"], json!(1));
        assert_eq!(created["label"], json!("Version 1"));
        assert_eq!(created["source"], json!("manual"));
        assert_eq!(created["current"], json!(true));
        assert_eq!(
            created["contentDigest"],
            json!(sha256_hex("<!DOCTYPE html>\n".as_bytes()))
        );
        // 第二次：已有历史，不再合成。
        assert!(
            store
                .ensure_baseline("index.html", "other")
                .expect("再写历史")
                .is_none()
        );
    }

    #[test]
    fn legacy_manifest_without_current_id_uses_last_entry() {
        let dir = temp_project("legacy");
        let store = VersionStore::for_file(&dir, "index.html");
        std::fs::create_dir_all(&store.root).expect("历史目录");
        std::fs::write(
            store.root.join(VERSION_MANIFEST),
            r#"{"schemaVersion":1,"entries":[
                {"id":"v1","version":1,"createdAt":1,"source":"ai","size":1,"contentPath":"0001-v1.html"},
                {"id":"v2","version":2,"createdAt":2,"source":"ai","size":1,"contentPath":"0002-v2.html"}
            ]}"#,
        )
        .expect("写清单");
        let state = store.read("index.html");
        assert_eq!(state.current_version_id.as_deref(), Some("v2"));
        let public = state.to_public();
        assert_eq!(public[1]["current"], json!(true));
        assert_eq!(public[0]["current"], json!(false));
    }

    #[test]
    fn internal_version_paths_are_detected() {
        assert!(is_internal_version_path(".file-versions/abc/manifest.json"));
        assert!(is_internal_version_path("sub/.file-versions/x.html"));
        assert!(!is_internal_version_path("index.html"));
    }
}
