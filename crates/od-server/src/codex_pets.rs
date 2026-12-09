//! 内置宠物与社区宠物同步（对齐上游 `apps/daemon/src/codex-pets.ts` 与
//! `community-pets-sync.ts`）。
//!
//! 磁盘形状（hatch-pet 的 `codex-pet-contract.md`）：
//!
//! ```text
//! <root>/<id>/
//!   pet.json          # { id?, displayName?, description?, spritesheetPath? }
//!   spritesheet.webp  # 1536×1872 的 8×9 图集（也接受 .png / .gif）
//! ```
//!
//! 两个根：用户自己的 `${CODEX_HOME:-$HOME/.codex}/pets` 与随包发布的
//! `assets-vendor/community-pets`。同 id 时**用户的副本优先**（重生成本地副本是支持的工作流），
//! 但 `bundled` 标记仍按「是否属于随包集合」判定，所以用户在「内置」页里不会看到空列表。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

/// 随包发布的社区宠物目录（相对仓库根，与其它 `assets-vendor/*` 一致）。
pub const BUNDLED_PETS_DIR: &str = "assets-vendor/community-pets";

/// 图集候选文件名，顺序即优先级（manifest 声明优先于这里的默认名）。
const SPRITESHEET_NAMES: [&str; 3] = ["spritesheet.webp", "spritesheet.png", "spritesheet.gif"];

/// 一个宠物的对外摘要（字段名与上游 `CodexPetSummaryRecord` 一一对应）。
#[derive(Debug, Clone, PartialEq)]
pub struct PetSummary {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub spritesheet_url: String,
    pub spritesheet_ext: String,
    pub hatched_at: i64,
    pub bundled: bool,
}

impl PetSummary {
    /// 序列化成上游的 camelCase 形状。
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "displayName": self.display_name,
            "description": self.description,
            "spritesheetUrl": self.spritesheet_url,
            "spritesheetExt": self.spritesheet_ext,
            "hatchedAt": self.hatched_at,
            "bundled": self.bundled,
        })
    }
}

/// 宠物列表（`GET /api/codex-pets` 的响应）。
#[derive(Debug, Clone)]
pub struct PetListing {
    pub pets: Vec<PetSummary>,
    pub root_dir: String,
}

impl PetListing {
    pub fn to_json(&self) -> Value {
        json!({
            "pets": self.pets.iter().map(PetSummary::to_json).collect::<Vec<_>>(),
            "rootDir": self.root_dir,
        })
    }
}

/// 命中的图集：绝对路径 + 扩展名（用于选 MIME）。
#[derive(Debug, Clone, PartialEq)]
pub struct Spritesheet {
    pub abs_path: PathBuf,
    pub ext: String,
}

impl Spritesheet {
    /// `.webp` → `image/webp`，`.gif` → `image/gif`，其余按 PNG（与上游同规则）。
    pub fn mime(&self) -> &'static str {
        match self.ext.as_str() {
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        }
    }
}

/// 社区同步的结果（`POST /api/codex-pets/sync` 的响应）。
#[derive(Debug, Clone, Default)]
pub struct SyncResult {
    pub wrote: usize,
    pub skipped: usize,
    pub failed: usize,
    pub total: usize,
    pub root_dir: String,
    pub errors: Vec<String>,
}

impl SyncResult {
    pub fn to_json(&self) -> Value {
        json!({
            "wrote": self.wrote,
            "skipped": self.skipped,
            "failed": self.failed,
            "total": self.total,
            "rootDir": self.root_dir,
            "errors": self.errors,
        })
    }
}

/// 同步来源：`all` / `petshare` / `hatchery`（非法值按 `all`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncSource {
    All,
    Petshare,
    Hatchery,
}

impl SyncSource {
    /// 从请求体的 `source` 字段解析，与上游同样「未知即 all」。
    pub fn parse(raw: Option<&str>) -> Self {
        match raw {
            Some("petshare") => Self::Petshare,
            Some("hatchery") => Self::Hatchery,
            _ => Self::All,
        }
    }

    fn wants_petshare(self) -> bool {
        matches!(self, Self::All | Self::Petshare)
    }

    fn wants_hatchery(self) -> bool {
        matches!(self, Self::All | Self::Hatchery)
    }
}

/// 宠物仓库：两个根 + 扫描/下发能力。
#[derive(Debug, Clone)]
pub struct CodexPets {
    user_root: PathBuf,
    bundled_root: Option<PathBuf>,
}

impl Default for CodexPets {
    fn default() -> Self {
        Self {
            user_root: resolve_user_root(),
            bundled_root: Some(crate::paths::asset(BUNDLED_PETS_DIR)),
        }
    }
}

impl CodexPets {
    /// 指定两个根（测试用；生产走 `default()`）。
    pub fn with_roots(user_root: PathBuf, bundled_root: Option<PathBuf>) -> Self {
        Self {
            user_root,
            bundled_root,
        }
    }

    /// 用户根（也用作响应里的 `rootDir`）。
    pub fn user_root(&self) -> &Path {
        &self.user_root
    }

    /// 列出全部宠物：用户根先扫（同 id 抢占），随包根后扫，最后按 `hatchedAt` 倒序。
    pub fn list(&self, base_url: &str) -> PetListing {
        let bundled_ids = self
            .bundled_root
            .as_deref()
            .map(read_bundled_ids)
            .unwrap_or_default();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut pets: Vec<PetSummary> = Vec::new();
        scan_root(
            &self.user_root,
            base_url,
            false,
            &bundled_ids,
            &mut seen,
            &mut pets,
        );
        if let Some(root) = self.bundled_root.as_deref() {
            scan_root(root, base_url, true, &bundled_ids, &mut seen, &mut pets);
        }
        // 「最近孵化的在前」：随包宠物时间戳再新也排不到今天刚同步下来的。
        pets.sort_by(|left, right| right.hatched_at.cmp(&left.hatched_at));
        PetListing {
            pets,
            root_dir: self.user_root.display().to_string(),
        }
    }

    /// 取某个 id 的图集：用户根优先，其次随包根；都找不到返回 `None`（路由回 404）。
    pub fn spritesheet(&self, id: &str) -> Option<Spritesheet> {
        let safe_id = sanitize_id(id);
        if safe_id.is_empty() {
            return None;
        }
        let roots: Vec<&Path> = std::iter::once(self.user_root.as_path())
            .chain(self.bundled_root.as_deref())
            .collect();
        for root in roots {
            let dir = root.join(&safe_id);
            let manifest = read_manifest(&dir);
            if let Some(sheet) = pick_spritesheet(&dir, &manifest) {
                return Some(sheet);
            }
        }
        None
    }

    /// 从社区目录同步宠物到用户根。网络错误不抛异常，收进 `errors` 并继续。
    pub fn sync(&self, source: SyncSource, force: bool) -> SyncResult {
        let mut result = SyncResult {
            root_dir: self.user_root.display().to_string(),
            ..SyncResult::default()
        };
        if let Err(err) = fs::create_dir_all(&self.user_root) {
            result.errors.push(format!("create pets root failed: {err}"));
            return result;
        }

        // 1. 拉目录（每个来源单独容错，一个挂了不影响另一个）。
        let mut tasks: Vec<PetTask> = Vec::new();
        if source.wants_petshare() {
            match list_petshare() {
                Ok(mut found) => tasks.append(&mut found),
                Err(err) => result.errors.push(err),
            }
        }
        if source.wants_hatchery() {
            match list_hatchery() {
                Ok(mut found) => tasks.append(&mut found),
                Err(err) => result.errors.push(err),
            }
        }

        // 2. 同 folder 去重：先到先得（与上游一致）。
        let mut unique: BTreeMap<String, PetTask> = BTreeMap::new();
        for task in tasks {
            unique.entry(task.folder.clone()).or_insert(task);
        }
        result.total = unique.len();

        // 3. 并发下载（默认 6，与上游默认一致）。
        let jobs: Vec<PetTask> = unique.into_values().collect();
        let outcomes = run_pool(&jobs, 6, |task| write_pet(task, &self.user_root, force));
        for outcome in outcomes {
            match outcome {
                Ok(PetWrite::Wrote) => result.wrote += 1,
                Ok(PetWrite::Skipped) => result.skipped += 1,
                Err(err) => {
                    result.failed += 1;
                    // 上游把 surfaced 错误封顶 10 条，避免整库坏掉时回一个巨大的 JSON。
                    if result.errors.len() < 10 {
                        result.errors.push(err);
                    }
                }
            }
        }
        result
    }
}

/// 用户根：`CODEX_HOME` 优先，否则 `$HOME/.codex`，再拼 `pets`。
pub fn resolve_user_root() -> PathBuf {
    let home = std::env::var("CODEX_HOME")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let user_home = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_default();
            PathBuf::from(user_home).join(".codex")
        });
    home.join("pets")
}

/// 扫一个根：目录名是身份，manifest 只提供展示字段。
fn scan_root(
    root: &Path,
    base_url: &str,
    bundled_fallback: bool,
    bundled_ids: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<PetSummary>,
) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if !is_dir {
            continue;
        }
        let folder = entry.file_name().to_string_lossy().to_string();
        let safe_id = sanitize_id(&folder);
        // 目录名与对外 id 必须一致：`/:id/spritesheet` 直接按它解析。
        if safe_id.is_empty() || !seen.insert(safe_id.clone()) {
            continue;
        }
        let dir = entry.path();
        let manifest = read_manifest(&dir);
        let Some(sheet) = pick_spritesheet(&dir, &manifest) else {
            seen.remove(&safe_id);
            continue;
        };
        let hatched_at = fs::metadata(&sheet.abs_path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|elapsed| elapsed.as_millis() as i64)
            .unwrap_or(0);
        out.push(PetSummary {
            spritesheet_url: format!(
                "{base_url}/api/codex-pets/{}/spritesheet",
                encode_component(&safe_id)
            ),
            display_name: pick_string(&manifest, "displayName")
                .unwrap_or_else(|| pretty_name(&folder)),
            description: pick_string(&manifest, "description").unwrap_or_default(),
            spritesheet_ext: sheet.ext,
            hatched_at,
            bundled: bundled_ids.contains(&safe_id) || bundled_fallback,
            id: safe_id,
        });
    }
}

/// 随包集合的 id 清单：决定 `bundled` 标记（与「实际从哪个根读到」无关）。
fn read_bundled_ids(root: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Ok(entries) = fs::read_dir(root) else {
        return ids;
    };
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let safe_id = sanitize_id(&entry.file_name().to_string_lossy());
        if !safe_id.is_empty() {
            ids.insert(safe_id);
        }
    }
    ids
}

/// 读 `pet.json`；缺失或损坏都退化为空对象（手工丢进去的宠物仍要能列出来）。
fn read_manifest(dir: &Path) -> Value {
    fs::read_to_string(dir.join("pet.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// 选图集：manifest 声明的相对路径优先（且必须留在宠物目录内），否则按默认名依次试。
fn pick_spritesheet(dir: &Path, manifest: &Value) -> Option<Spritesheet> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(declared) = pick_string(manifest, "spritesheetPath") {
        let abs = normalize_path(&dir.join(&declared));
        let inside = abs.starts_with(normalize_path(dir));
        if inside {
            candidates.push(abs);
        }
    }
    candidates.extend(SPRITESHEET_NAMES.iter().map(|name| dir.join(name)));
    candidates.into_iter().find_map(|abs| {
        let is_file = fs::metadata(&abs).map(|meta| meta.is_file()).unwrap_or(false);
        if !is_file {
            return None;
        }
        let ext = abs
            .extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "png".to_string());
        Some(Spritesheet { abs_path: abs, ext })
    })
}

/// 展开 `..` / `.`，用于「声明路径不得逃出宠物目录」的判断。
fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// 目录名清洗：只留 `[a-zA-Z0-9._-]`，折叠连续点，去首尾标点，限长 80，含 `..` 直接判空。
pub fn sanitize_id(value: &str) -> String {
    let filtered: String = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect();
    let mut collapsed = String::with_capacity(filtered.len());
    let mut previous_dot = false;
    for ch in filtered.chars() {
        if ch == '.' {
            if previous_dot {
                continue;
            }
            previous_dot = true;
        } else {
            previous_dot = false;
        }
        collapsed.push(ch);
    }
    let trimmed = collapsed
        .trim_matches(|ch| matches!(ch, '.' | '_' | '-'))
        .to_string();
    let limited: String = trimmed.chars().take(80).collect();
    if limited.contains("..") {
        return String::new();
    }
    limited
}

/// 同步落盘用的 folder 名：比 `sanitize_id` 更严（小写、非安全字符压成 `-`）。
fn sanitize_folder(value: &str) -> String {
    let lowered = value.to_ascii_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut previous_dash = false;
    for ch in lowered.chars() {
        let keep = ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-');
        if keep && !(ch == '-' && previous_dash && out.ends_with('-')) {
            out.push(ch);
            previous_dash = ch == '-';
        } else if !keep {
            if !previous_dash {
                out.push('-');
                previous_dash = true;
            }
        }
    }
    let trimmed = out.trim_matches(|ch| matches!(ch, '.' | '_' | '-')).to_string();
    trimmed.chars().take(80).collect()
}

/// 取 JSON 里的非空字符串字段（与上游 `pickString` 同语义：trim 后为空视为缺失）。
fn pick_string(manifest: &Value, key: &str) -> Option<String> {
    let value = manifest.get(key)?.as_str()?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// `clippit` → `Clippit`，`nyako-shigure` → `Nyako Shigure`。
fn pretty_name(folder: &str) -> String {
    folder
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 与 JS `encodeURIComponent` 等价的最小实现（保留 `A-Za-z0-9-_.!~*'()`）。
fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 社区同步
// ---------------------------------------------------------------------------

const PETSHARE_BASE: &str = "https://ihzwckyzfcuktrljwpha.supabase.co/functions/v1/petshare";
const PETSHARE_PAGE_SIZE: usize = 24;
const HATCHERY_LIST: &str = "https://j20.nz/hatchery/api/pets.json";

/// 一个待下载的宠物。
#[derive(Debug, Clone)]
struct PetTask {
    folder: String,
    manifest: Value,
    spritesheet_url: String,
    spritesheet_ext: String,
}

/// 落盘结果：新写 / 已有跳过。
#[derive(Debug, Clone, Copy, PartialEq)]
enum PetWrite {
    Wrote,
    Skipped,
}

/// Codex Pet Share 目录（分页）。
fn list_petshare() -> Result<Vec<PetTask>, String> {
    let mut tasks = Vec::new();
    let mut page = 1usize;
    loop {
        let url = format!("{PETSHARE_BASE}/api/pets?page={page}&pageSize={PETSHARE_PAGE_SIZE}");
        let body = http_get_json(&url)?;
        let pets = body
            .get("pets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for pet in pets {
            let raw_id = pet.get("id").map(value_to_text).unwrap_or_default();
            let folder = sanitize_folder(&raw_id);
            if folder.is_empty() {
                continue;
            }
            let declared = pet.get("spritesheetUrl").map(value_to_text).unwrap_or_default();
            let spritesheet_url = if declared.starts_with("http") {
                declared
            } else {
                format!("{PETSHARE_BASE}{declared}")
            };
            let ext_source = pet
                .get("spritesheetPath")
                .map(value_to_text)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| spritesheet_url.clone());
            let ext = ext_of(&ext_source);
            let tags = pet
                .get("tags")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            tasks.push(PetTask {
                folder,
                manifest: json!({
                    "id": pet.get("id").cloned().unwrap_or(Value::Null),
                    "displayName": pet.get("displayName").cloned().unwrap_or(Value::Null),
                    "description": pet.get("description").cloned().unwrap_or(json!("")),
                    "spritesheetPath": format!("spritesheet.{ext}"),
                    "author": pet.get("ownerName").cloned().unwrap_or(Value::Null),
                    "tags": tags,
                    "source": "codex-pet-share",
                    "sourceUrl": format!(
                        "https://codex-pet-share.pages.dev/#/pets/{}",
                        encode_component(&raw_id)
                    ),
                }),
                spritesheet_url,
                spritesheet_ext: ext,
            });
        }
        let total_pages = body
            .get("totalPages")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .max(1);
        if page as u64 >= total_pages {
            break;
        }
        page += 1;
    }
    Ok(tasks)
}

/// j20 Hatchery 目录（单页）。
fn list_hatchery() -> Result<Vec<PetTask>, String> {
    let body = http_get_json(HATCHERY_LIST)?;
    let pets = body
        .get("pets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut tasks = Vec::new();
    for pet in pets {
        let id_source = pet
            .get("petManifestId")
            .map(value_to_text)
            .filter(|value| !value.is_empty())
            .or_else(|| pet.get("id").map(value_to_text))
            .unwrap_or_default();
        let folder = sanitize_folder(&id_source);
        let spritesheet_url = pet.get("spritesheetUrl").map(value_to_text).unwrap_or_default();
        if folder.is_empty() || spritesheet_url.is_empty() {
            continue;
        }
        let ext = ext_of(&spritesheet_url);
        tasks.push(PetTask {
            folder,
            manifest: json!({
                "id": if id_source.is_empty() { Value::Null } else { json!(id_source) },
                "displayName": pet.get("displayName").cloned().unwrap_or(Value::Null),
                "description": pet.get("description").cloned().unwrap_or(json!("")),
                "spritesheetPath": "spritesheet.webp",
                "author": pet.get("authorLabel").cloned().unwrap_or(Value::Null),
                "authorXUrl": pet.get("authorXUrl").cloned().unwrap_or(Value::Null),
                "source": "j20-hatchery",
                "sourceUrl": pet.get("galleryUrl").cloned().unwrap_or(Value::Null),
            }),
            spritesheet_url,
            spritesheet_ext: ext,
        });
    }
    Ok(tasks)
}

/// `?query` 之后的部分不参与扩展名判断；未知扩展名按 `webp`（与上游一致）。
fn ext_of(url: &str) -> String {
    let clean = url.split('?').next().unwrap_or("");
    let ext = clean.rsplit('.').next().unwrap_or("webp").to_ascii_lowercase();
    match ext.as_str() {
        "webp" | "png" | "gif" => ext,
        _ => "webp".to_string(),
    }
}

/// JSON 字段的文本化：字符串原样，数字/布尔按其字面量。
fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// GET 一个 JSON 接口；错误信息保留上游的两段式文案（`... failed: 404 Not Found`）。
fn http_get_json(url: &str) -> Result<Value, String> {
    let body = http_get_bytes(url)?;
    serde_json::from_slice::<Value>(&body).map_err(|err| format!("parse {url} failed: {err}"))
}

/// GET 二进制/文本；非 2xx 转成带状态码的错误。
///
/// 全局超时 8 秒：社区图集有的挂在被墙的域名上（本机实测 firebasestorage 直接超时），
/// ureq 默认无超时会把这个请求挂死，设置页就只能干等；8 秒 × 34 个宠物 ÷ 6 并发 ≈ 45 秒封顶。
fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let response = ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .build()
        .call()
        .map_err(|err| describe_ureq_error(url, err))?;
    response
        .into_body()
        .read_to_vec()
        .map_err(|err| format!("read {url} failed: {err}"))
}

/// 把 ureq 的错误整理成「URL + 状态码」，便于直接显示在设置页。
fn describe_ureq_error(url: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::StatusCode(code) => format!("{url} failed: {code}"),
        other => format!("{url} failed: {other}"),
    }
}

/// 写一个宠物：非 `force` 且两个文件都在就跳过；否则下载并校验魔数再落盘。
fn write_pet(task: &PetTask, out_root: &Path, force: bool) -> Result<PetWrite, String> {
    let dir = out_root.join(&task.folder);
    let sheet_path = dir.join(format!("spritesheet.{}", task.spritesheet_ext));
    let manifest_path = dir.join("pet.json");
    if !force && sheet_path.is_file() && manifest_path.is_file() {
        return Ok(PetWrite::Skipped);
    }
    fs::create_dir_all(&dir).map_err(|err| format!("{}: mkdir failed: {err}", task.folder))?;
    let bytes = http_get_bytes(&task.spritesheet_url)
        .map_err(|err| format!("{}: {err}", task.folder))?;
    if bytes.len() < 16 {
        return Err(format!(
            "{}: spritesheet too small ({} bytes)",
            task.folder,
            bytes.len()
        ));
    }
    // 拒绝「HTML 错误页伪装成 .webp」，否则界面会采纳一只图集是 `<!doctype html>` 的宠物。
    if !is_supported_image(&bytes) {
        return Err(format!("{}: spritesheet is not webp/png/gif", task.folder));
    }
    fs::write(&sheet_path, &bytes).map_err(|err| format!("{}: write sheet failed: {err}", task.folder))?;
    let manifest = serde_json::to_string_pretty(&task.manifest).unwrap_or_else(|_| "{}".to_string());
    fs::write(&manifest_path, format!("{manifest}\n"))
        .map_err(|err| format!("{}: write manifest failed: {err}", task.folder))?;
    Ok(PetWrite::Wrote)
}

/// 图集魔数校验：WEBP（RIFF....WEBP）/ PNG / GIF87a|GIF89a。
fn is_supported_image(bytes: &[u8]) -> bool {
    let ascii = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .map(|slice| slice.to_vec())
            .unwrap_or_default()
    };
    let is_webp = ascii(0..4) == b"RIFF" && ascii(8..12) == b"WEBP";
    let is_png = ascii(0..8) == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let head = ascii(0..6);
    let is_gif = head == b"GIF87a" || head == b"GIF89a";
    is_webp || is_png || is_gif
}

/// 定长并发池：按 `concurrency` 起线程，逐个领任务，保持结果顺序无关（只需聚合计数）。
fn run_pool<T, R, F>(items: &[T], concurrency: usize, worker: F) -> Vec<R>
where
    T: Sync + Clone,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if items.is_empty() {
        return Vec::new();
    }
    let workers = concurrency.max(1).min(items.len());
    let cursor = std::sync::atomic::AtomicUsize::new(0);
    let mut collected: Vec<R> = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let cursor = &cursor;
                let worker = &worker;
                scope.spawn(move || {
                    let mut local: Vec<R> = Vec::new();
                    loop {
                        let index = cursor.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let Some(item) = items.get(index) else {
                            break;
                        };
                        local.push(worker(item));
                    }
                    local
                })
            })
            .collect();
        for handle in handles {
            match handle.join() {
                Ok(mut part) => collected.append(&mut part),
                Err(_) => collected.push(worker(&items[0])),
            }
        }
    });
    collected
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个临时宠物目录：`<root>/<id>/{pet.json,spritesheet.webp}`。
    fn make_pet(root: &Path, folder: &str, display: Option<&str>) {
        let dir = root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spritesheet.webp"), b"RIFF____WEBP").unwrap();
        let manifest = match display {
            Some(name) => json!({ "displayName": name, "description": "desc" }),
            None => json!({}),
        };
        fs::write(dir.join("pet.json"), manifest.to_string()).unwrap();
    }

    /// 结构体名字段清洗：非法字符被丢弃，`..` 直接判空。
    #[test]
    fn sanitize_id_matches_upstream_rules() {
        assert_eq!(sanitize_id("nyako-shigure"), "nyako-shigure");
        assert_eq!(sanitize_id("../etc/passwd"), "etcpasswd");
        // 上游先折叠连续点为单个点，再检查 `..`，所以 `foo..bar` 会变成 `foo.bar` 而不是空。
        assert_eq!(sanitize_id("foo..bar"), "foo.bar");
        assert_eq!(sanitize_id("  "), "");
        assert_eq!(sanitize_id("-._id_-"), "id");
    }

    /// 列表：用户根优先、随包集合决定 `bundled`、按 mtime 倒序、URL 带编码。
    #[test]
    fn listing_prefers_user_copy_and_keeps_bundled_flag() {
        let temp = std::env::temp_dir().join(format!("od-pets-{}", uuid::Uuid::new_v4()));
        let user = temp.join("user");
        let bundled = temp.join("bundled");
        make_pet(&user, "clippit", Some("My Clippy"));
        make_pet(&bundled, "clippit", Some("Clippy"));
        make_pet(&bundled, "dario", None);

        let pets = CodexPets::with_roots(user.clone(), Some(bundled.clone()));
        let listing = pets.list("");
        assert_eq!(listing.root_dir, user.display().to_string());
        assert_eq!(listing.pets.len(), 2);

        let clippit = listing.pets.iter().find(|pet| pet.id == "clippit").unwrap();
        // 用户的副本优先（展示名跟着用户副本走），但 bundled 标记按随包集合判定。
        assert_eq!(clippit.display_name, "My Clippy");
        assert!(clippit.bundled);
        let dario = listing.pets.iter().find(|pet| pet.id == "dario").unwrap();
        // manifest 没有 displayName 时用目录名美化。
        assert_eq!(dario.display_name, "Dario");
        assert_eq!(
            dario.spritesheet_url,
            "/api/codex-pets/dario/spritesheet"
        );
        assert_eq!(dario.spritesheet_ext, "webp");

        fs::remove_dir_all(&temp).ok();
    }

    /// 图集解析：manifest 声明路径优先，且不能逃出宠物目录。
    #[test]
    fn spritesheet_honours_manifest_but_stays_inside() {
        let temp = std::env::temp_dir().join(format!("od-pets-{}", uuid::Uuid::new_v4()));
        let dir = temp.join("hatch");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("custom.png"), b"PNG").unwrap();
        fs::write(
            dir.join("pet.json"),
            json!({ "spritesheetPath": "custom.png" }).to_string(),
        )
        .unwrap();
        let pets = CodexPets::with_roots(temp.clone(), None);
        let sheet = pets.spritesheet("hatch").expect("declared sheet");
        assert_eq!(sheet.ext, "png");
        assert_eq!(sheet.mime(), "image/png");

        fs::write(
            dir.join("pet.json"),
            json!({ "spritesheetPath": "../../escape.png" }).to_string(),
        )
        .unwrap();
        // 逃逸路径被丢弃后，默认名也找不到 → None。
        assert!(pets.spritesheet("hatch").is_none());
        // 带路径片段的 id 会被清洗成目录名，不会跳出根。
        assert_eq!(sanitize_id("../hatch"), "hatch");
        fs::remove_dir_all(&temp).ok();
    }
}
