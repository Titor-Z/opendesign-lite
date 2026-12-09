//! `POST /api/projects/:id/design-system-copy`：把普通项目复制成设计系统工作区。
//!
//! 逐段对照上游 `apps/daemon/src/routes/project/index.ts:4951`：
//! 先查源项目 → 拒绝已是设计系统的项目 → 建 `user:<slug>` 设计系统 →
//! 复制源文件 → 插入项目/会话 → 写 `context/source-context.md` →
//! 生成 `pendingPrompt` → 把设计系统 `projectId` 绑回新项目。
//!
//! 任一步失败都整体回滚：删数据库行、删目标项目目录、删刚建的设计系统目录，
//! 不允许留下“项目存在但设计系统不存在”的半成品。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::design_systems::user_store;
use crate::project_create::{NewProject, create_project};
use crate::projects::{ProjectRow, get_project};

/// 请求体里本端点支持的字段。
pub struct CopyInput {
    /// 可选的显式标题；未给时由源项目名推导。
    pub name: Option<String>,
    /// 可选的待发送提示词；未给时由上游模板生成。
    pub pending_prompt: Option<String>,
}

/// 成功响应。字段顺序按上游响应体排列。
pub struct CopyResponse {
    /// 新建的项目行。
    pub project: ProjectRow,
    /// 新建的会话 id。
    pub conversation_id: String,
    /// 新建的设计系统 id（`user:<slug>`）。
    pub design_system_id: String,
    /// 已复制的文件相对路径。
    pub copied_files: Vec<String>,
}

/// 可映射到 HTTP 失败响应的错误。
#[derive(Debug)]
pub enum CopyError {
    /// 源项目不存在。
    SourceNotFound,
    /// 源项目本身就是设计系统工作区。
    AlreadyDesignSystem,
    /// 其余可预期失败；消息尽量带上文件名。
    BadRequest(String),
}

impl CopyError {
    /// 转成 `(状态码, 错误码, 消息)`，由 HTTP 层组装响应体。
    pub fn parts(&self) -> (u16, &'static str, String) {
        match self {
            CopyError::SourceNotFound => (404, "PROJECT_NOT_FOUND", "not found".to_string()),
            CopyError::AlreadyDesignSystem => (
                400,
                "PROJECT_ALREADY_DESIGN_SYSTEM",
                "project is already a design-system workspace".to_string(),
            ),
            CopyError::BadRequest(message) => (400, "BAD_REQUEST", format!("Error: {message}")),
        }
    }
}

/// 解析请求体；非字符串字段按上游 `??` 语义忽略。
pub fn input_from_body(body: &Value) -> CopyInput {
    CopyInput {
        name: body.get("name").and_then(Value::as_str).map(str::to_string),
        pending_prompt: body
            .get("pendingPrompt")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

/// 执行复制。调用方负责持有数据库互斥量。
pub fn copy_project(
    data_dir: &Path,
    connection: &Connection,
    source_id: &str,
    input: &CopyInput,
) -> Result<CopyResponse, CopyError> {
    let projects_root = crate::paths::managed_projects_root(data_dir);
    copy_project_into(data_dir, &projects_root, connection, source_id, input)
}

/// 带显式项目根的复制实现。
///
/// 生产路径用 `managed_projects_root`；测试用它把目录限制在临时目录，
/// 避免改 `OD_PROJECTS_DIR` 影响并行测试。
pub fn copy_project_into(
    data_dir: &Path,
    projects_root: &Path,
    connection: &Connection,
    source_id: &str,
    input: &CopyInput,
) -> Result<CopyResponse, CopyError> {
    let source = get_project(connection, source_id)
        .map_err(|error| CopyError::BadRequest(error.to_string()))?
        .ok_or(CopyError::SourceNotFound)?;
    if is_design_system_like(&source) {
        return Err(CopyError::AlreadyDesignSystem);
    }

    let source_metadata = source.metadata.clone().unwrap_or_else(|| json!({}));
    let source_notes = format!(
        "Created from OpenDesign project \"{}\" ({}).",
        source.name, source.id
    );
    let target_name = normalize_copy_name(input.name.as_deref(), &source);
    let design_system_title = user_store::normalize_title(Some(&target_name));
    let requested_prompt = normalize_pending_prompt(input.pending_prompt.as_deref());

    let root = crate::design_systems::user_root(data_dir);
    let created = user_store::reserve_directory(&root, &design_system_title)
        .map_err(|error| CopyError::BadRequest(error.to_string()))?;

    // 设计系统先落盘；下面的闭包里任何失败都要连它一起回滚。
    if let Err(error) = write_design_system(&root, &created, &design_system_title, &source_notes) {
        let _ = user_store::remove(&root, &created.dir_id);
        return Err(error);
    }

    let target_id = uuid::Uuid::new_v4().to_string();
    let conversation_id = uuid::Uuid::new_v4().to_string();
    let target_dir = projects_root.join(&target_id);
    let metadata = json!({
        "kind": "other",
        "importedFrom": "design-system",
        "entryFile": "DESIGN.md",
        "sourceFileName": created.id,
        "nameSource": "generated",
        "sourceProjectId": source.id,
        "sourceProjectName": source.name,
    });

    let mut copied_files: Vec<String> = Vec::new();
    let mut inserted = false;
    let outcome = (|| -> Result<(), CopyError> {
        std::fs::create_dir_all(&target_dir)
            .map_err(|error| CopyError::BadRequest(error.to_string()))?;
        copy_source_files(
            data_dir,
            &source,
            &target_dir,
            &mut copied_files,
        )?;

        let pending_prompt = requested_prompt.clone().unwrap_or_else(|| {
            build_pending_prompt(&source, &target_id, &created.id, &copied_files, &source_metadata)
        });
        let new_project = NewProject {
            id: target_id.clone(),
            name: target_name.clone(),
            skill_id: None,
            design_system_id: Some(created.id.clone()),
            pending_prompt: Some(pending_prompt),
            metadata: Some(
                serde_json::to_string(&metadata)
                    .map_err(|error| CopyError::BadRequest(error.to_string()))?,
            ),
            conversation_id: Some(conversation_id.clone()),
            project_location_id: None,
        };
        let now = now_ms();
        create_project(connection, &new_project, now)
            .map_err(|error| CopyError::BadRequest(error.to_string()))?;
        inserted = true;
        // 上游这里插入的会话 title 是 null；`create_project` 默认写项目名，
        // 所以新增端点必须把它改回 null，否则会话列表会出现多余标题。
        connection
            .execute(
                "UPDATE conversations SET title = NULL WHERE id = ?1",
                rusqlite::params![conversation_id],
            )
            .map_err(|error| CopyError::BadRequest(error.to_string()))?;

        write_text_file(
            &target_dir.join("context").join("source-context.md"),
            &build_source_context(
                &source,
                &target_id,
                &created.id,
                &copied_files,
                &source_metadata,
            ),
        )?;
        user_store::link_project(&root, &created.dir_id, &target_id)
            .map_err(|error| CopyError::BadRequest(error.to_string()))?;
        Ok(())
    })();

    if let Err(error) = outcome {
        rollback(connection, inserted, &target_id, &root, &created.dir_id, &target_dir);
        return Err(error);
    }

    let project = get_project(connection, &target_id)
        .map_err(|error| CopyError::BadRequest(error.to_string()))?
        .ok_or_else(|| CopyError::BadRequest("created project not found".to_string()))?;
    Ok(CopyResponse {
        project,
        conversation_id,
        design_system_id: created.id,
        copied_files,
    })
}

/// 写 `DESIGN.md` + `metadata.json`，内容对齐上游 `createUserDesignSystem`。
fn write_design_system(
    root: &Path,
    created: &user_store::CreatedUserDesignSystem,
    title: &str,
    source_notes: &str,
) -> Result<(), CopyError> {
    // 上游 `createUserDesignSystem` 把 summary 与 sourceNotes 传给
    // `normalizeProvenance`：companyBlurb 来自 fallback summary，notes 与
    // sourceNotes 都来自入参。`provenanceToNotes` 再把它们拼成三行。
    let provenance_notes = format!(
        "Company/product context: {source_notes}\nAdditional notes: {source_notes}\n{source_notes}"
    );
    let body = build_design_system_body(
        title,
        "Project Design System",
        "web",
        source_notes,
        &provenance_notes,
    );
    user_store::write_design_md(&created.dir, &body)
        .map_err(|error| CopyError::BadRequest(error.to_string()))?;
    let now = user_store::iso_now();
    let metadata = json!({
        "title": title,
        "category": "Project Design System",
        "surface": "web",
        "status": "draft",
        "artifactMode": "agent-managed",
        "createdAt": now,
        "updatedAt": now,
        "provenance": {
            "companyBlurb": source_notes,
            "notes": source_notes,
            "sourceNotes": source_notes,
        },
    });
    user_store::write_metadata(root, &created.dir_id, &metadata)
        .map_err(|error| CopyError::BadRequest(error.to_string()))
}

/// 复制源项目全部文件；旁挂的 `<name>.artifact.json` 一并保留。
fn copy_source_files(
    data_dir: &Path,
    source: &ProjectRow,
    target_dir: &Path,
    copied: &mut Vec<String>,
) -> Result<(), CopyError> {
    let source_dir = crate::files::project_dir(data_dir, &source.id, source.metadata.as_ref());
    for entry in crate::files::list_files(&source_dir, None) {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        let bytes = std::fs::read(source_dir.join(name)).map_err(|error| {
            CopyError::BadRequest(format!("{name}: {error}"))
        })?;
        write_bytes_file(&target_dir.join(name), &bytes)?;
        let sidecar = format!("{name}.artifact.json");
        if let Ok(sidecar_bytes) = std::fs::read(source_dir.join(&sidecar)) {
            write_bytes_file(&target_dir.join(&sidecar), &sidecar_bytes)?;
        }
        copied.push(name.to_string());
    }
    Ok(())
}

/// 回滚：删库行、删目标目录、删设计系统目录，顺序与上游一致。
fn rollback(
    connection: &Connection,
    inserted: bool,
    target_id: &str,
    ds_root: &Path,
    dir_id: &str,
    target_dir: &Path,
) {
    if inserted {
        let _ = crate::projects::delete_project(connection, target_id);
        let _ = connection.execute(
            "DELETE FROM conversations WHERE project_id = ?1",
            rusqlite::params![target_id],
        );
    }
    let _ = std::fs::remove_dir_all(target_dir);
    let _ = user_store::remove(ds_root, dir_id);
}

/// 上游 `isDesignSystemLikeProject`。
fn is_design_system_like(project: &ProjectRow) -> bool {
    let Some(metadata) = project.metadata.as_ref() else {
        return false;
    };
    let imported_from = metadata
        .get("importedFrom")
        .and_then(Value::as_str)
        .unwrap_or_default();
    metadata.get("kind").and_then(Value::as_str) == Some("brand")
        || imported_from == "design-system"
        || imported_from == "brand-extraction"
        || metadata
            .get("brandDesignSystemId")
            .and_then(Value::as_str)
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
}

/// 上游 `normalizeDesignSystemCopyName`。
fn normalize_copy_name(explicit: Option<&str>, source: &ProjectRow) -> String {
    let explicit = explicit.map(str::trim).unwrap_or_default();
    if !explicit.is_empty() {
        return user_store::truncate_utf16(explicit, 160);
    }
    let source_name = source.name.trim();
    let source_name = if source_name.is_empty() {
        "Untitled"
    } else {
        source_name
    };
    static PHRASE: OnceLock<Regex> = OnceLock::new();
    let has_phrase = PHRASE
        .get_or_init(|| Regex::new(r"(?i)\bdesign system\b").expect("正则"))
        .is_match(source_name);
    let name = if has_phrase {
        source_name.to_string()
    } else {
        format!("{source_name} Design System")
    };
    user_store::truncate_utf16(&name, 160)
}

/// 上游 `normalizePendingPrompt`：非字符串或 trim 后为空 → None。
fn normalize_pending_prompt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// 源 metadata 的 pretty JSON；非对象按 `{}` 处理，对齐 `typeof` 判断。
fn pretty_metadata(metadata: &Value) -> String {
    let value = if metadata.is_object() {
        metadata.clone()
    } else {
        json!({})
    };
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
}

/// 上游 `buildDraftDesignSystemBody`，模板逐字符一致。
///
/// `summary` 是 `input.summary`；`source_context_notes` 是 `provenanceToNotes`
/// 的结果（多行），两者在上游不是同一个值。
fn build_design_system_body(
    title: &str,
    category: &str,
    surface: &str,
    summary: &str,
    source_context_notes: &str,
) -> String {
    let summary = if summary.trim().is_empty() {
        "A user-authored design system for future OpenDesign projects."
    } else {
        summary
    };
    // 上游 `buildDraftDesignSystemBody` 对 summary 与 sourceNotes 都过 `cleanText`：
    // 连续空白（包括换行）会被压成一个空格。
    let summary = summary.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned_source = source_context_notes
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let source_block = if cleaned_source.is_empty() {
        String::new()
    } else {
        format!("\nSource context: {cleaned_source}\n")
    };
    format!(
        "# {title}\n\n> Category: {category}\n> Surface: {surface}\n\n{summary}\n\n\
## 1. Visual Theme & Atmosphere\n\n\
Describe the visual mood, product context, and the feeling this system should create.\n\
{source_block}\n## 2. Color\n\n\
List brand colors, semantic roles, background surfaces, text colors, borders, and states.\n\n\
## 3. Typography\n\n\
Define display, heading, body, caption, and code typography. Include fallback stacks.\n\n\
## 4. Spacing\n\n\
Define the spacing scale, density, radius, and layout rhythm.\n\n\
## 5. Layout & Composition\n\n\
Describe grids, page structure, information density, navigation, and responsive behavior.\n\n\
## 6. Components\n\n\
Document buttons, cards, forms, tables, navigation, modals, and product-specific components.\n\n\
## 7. Motion & Interaction\n\n\
Define hover, focus, loading, transition, and reduced-motion behavior.\n\n\
## 8. Voice & Brand\n\n\
Describe copy style, terminology, capitalization, and tone.\n\n\
## 9. Anti-patterns\n\n\
List visual and interaction choices the agent must avoid when generating with this system.\n"
    )
}

/// 上游 `buildDesignSystemCopySourceContext`。
fn build_source_context(
    source: &ProjectRow,
    target_id: &str,
    design_system_id: &str,
    copied_files: &[String],
    metadata: &Value,
) -> String {
    let copied = if copied_files.is_empty() {
        "- (none)".to_string()
    } else {
        copied_files
            .iter()
            .map(|name| format!("- {name}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    [
        "# Source Project Context",
        "",
        "This design-system workspace was created from an existing OpenDesign project. Treat the copied project files as the primary source evidence for the generated design system.",
        "",
        "## Source project",
        "",
        &format!("- Source project id: {}", source.id),
        &format!("- Source project name: {}", source.name),
        &format!("- New design-system project id: {target_id}"),
        &format!("- New design-system id: {design_system_id}"),
        &format!(
            "- Source skill id: {}",
            source.skill_id.as_deref().unwrap_or("(none)")
        ),
        &format!(
            "- Source design system id: {}",
            source.design_system_id.as_deref().unwrap_or("(none)")
        ),
        "",
        "## Source metadata",
        "",
        "```json",
        &pretty_metadata(metadata),
        "```",
        "",
        "## Copied files",
        "",
        &copied,
        "",
        "## Skipped files",
        "",
        "- (none)",
        "",
        "## Generation contract",
        "",
        "- Read this file before editing design-system outputs.",
        "- Read the copied files directly from the project workspace; they are source evidence, not generated design-system output.",
        "- Preserve high-signal assets, source examples, UI surfaces, copy, tokens, typography, and interaction patterns from the copied project.",
        "- Generate a reusable OpenDesign design-system package in this same project: DESIGN.md, README.md, SKILL.md, colors_and_type.css, context/provenance, focused preview cards, preserved assets/build/fonts when available, and ui_kits/app/.",
        "- Before final response, run `\"$OD_NODE_BIN\" \"$OD_BIN\" tools connectors design-system-package-audit --path . --fail-on-warnings` and fix every actionable issue.",
        "",
    ]
    .join("\n")
}

/// 上游 `buildDesignSystemCopyPendingPrompt`。
fn build_pending_prompt(
    source: &ProjectRow,
    target_id: &str,
    design_system_id: &str,
    copied_files: &[String],
    metadata: &Value,
) -> String {
    let visible = copied_files
        .iter()
        .take(140)
        .map(|name| format!("  - {name}"))
        .collect::<Vec<_>>();
    let more = if copied_files.len() > visible.len() {
        format!(
            "  - ...and {} more files listed in context/source-context.md",
            copied_files.len() - visible.len()
        )
    } else {
        String::new()
    };
    let copied_block = if visible.is_empty() {
        "  - (none copied; rely on context/source-context.md and project metadata)".to_string()
    } else if more.is_empty() {
        visible.join("\n")
    } else {
        format!("{}\n{}", visible.join("\n"), more)
    };
    [
        "Create this project as a complete OpenDesign design system workspace.",
        "",
        "Autonomy requirement:",
        "- Do not ask setup or clarification questions during design-system generation.",
        "- Do not emit `<question-form>`, \"Quick brief — 30 seconds\", direction cards, choice cards, or any UI that waits for user input.",
        "- The source project already contains the evidence. Choose sensible defaults where details are missing and begin generating the design-system artifacts immediately.",
        "",
        "Source project handoff:",
        &format!("- Source project id: {}", source.id),
        &format!("- Source project name: {}", source.name),
        &format!("- New design-system project id: {target_id}"),
        &format!("- New design-system id: {design_system_id}"),
        "- Read `context/source-context.md` first. It lists the copied project files and original project metadata.",
        "- Treat every copied file, uploaded asset, reference image, browser snapshot, sketch, generated artifact, and context note in this workspace as design-system evidence.",
        "- Use the copied project outputs to infer real visual language, components, layout, interaction patterns, copy tone, tokens, typography, spacing, assets, and anti-patterns.",
        "- Do not create another project or another design-system id. Update this new design-system project in place.",
        "",
        "Source project metadata:",
        "```json",
        &pretty_metadata(metadata),
        "```",
        "",
        "Copied files to inspect:",
        &copied_block,
        "",
        "Expected output:",
        "- A clear `DESIGN.md` with product context, visual foundations, color, type, spacing, layout, components, motion, voice, and anti-patterns.",
        "- A reusable package: `README.md`, `SKILL.md`, `colors_and_type.css`, provenance notes, `assets/`, `build/` when runtime icons exist, optional `fonts/`, focused `preview/` cards, preserved source examples, and `ui_kits/app/`.",
        "- Preserve real source assets when evidence provides them: logos, app icons, tray icons, avatars, wordmarks, imagery, and font files belong in `assets/`, `build/`, or `fonts/`, not only in prose.",
        "- Preserve high-signal source/component examples outside `context/` when copied files include substantial implementation or artifact code. Do not replace them with tiny stubs.",
        "- Split review previews into focused cards for colors, typography, spacing, radius/shadows, components, brand assets, and applied UI surfaces. Preview cards must visibly load preserved files when available.",
        "- Build `ui_kits/app/` as an applied interface kit that reflects the source project, with an index page and component files when the evidence supports them. Do not leave it as a generic static mock.",
        "- Keep `README.md`, `SKILL.md`, `DESIGN.md`, preview manifest text, and `ui_kits/app/README.md` synchronized with the final file structure.",
        "",
        "Completion gate:",
        "- Finish only after the project contains reviewable design-system artifacts and the right-side Design System tab can inspect them.",
        "- Before your final response, run `\"$OD_NODE_BIN\" \"$OD_BIN\" tools connectors design-system-package-audit --path . --fail-on-warnings`.",
        "- Fix every audit error and design-quality warning. If an issue cannot be fixed because source evidence is missing, explain that blocker instead of claiming the design system is ready.",
        "",
        "When finished, summarize the generated files and name the first previews reviewers should inspect.",
    ]
    .into_iter()
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join("\n")
}

/// 写文本文件，自动建父目录。
fn write_text_file(path: &Path, text: &str) -> Result<(), CopyError> {
    write_bytes_file(path, text.as_bytes())
}

/// 写二进制文件，自动建父目录。
fn write_bytes_file(path: &Path, bytes: &[u8]) -> Result<(), CopyError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| CopyError::BadRequest(error.to_string()))?;
    }
    std::fs::write(path, bytes).map_err(|error| CopyError::BadRequest(error.to_string()))
}

/// 当前毫秒时间戳。
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 测试与上层共用的目标目录推导。
pub fn target_directory(data_dir: &Path, target_id: &str) -> PathBuf {
    crate::paths::managed_projects_root(data_dir).join(target_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_init::init_database;

    /// 测试环境：独立数据目录 + 独立项目根，避免写进真实用户目录。
    struct Fixture {
        data: PathBuf,
        projects: PathBuf,
        connection: Connection,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            let data = std::env::temp_dir().join(format!("od-ds-copy-{tag}"));
            let projects = data.join("projects-root");
            let _ = std::fs::remove_dir_all(&data);
            std::fs::create_dir_all(&projects).expect("数据目录");
            let connection = Connection::open_in_memory().expect("内存库");
            init_database(&connection).expect("初始化");
            Fixture {
                data,
                projects,
                connection,
            }
        }

        fn source(&self, id: &str, name: &str, metadata: Option<Value>) -> ProjectRow {
            let project = NewProject {
                id: id.to_string(),
                name: name.to_string(),
                skill_id: Some("skill-a".to_string()),
                design_system_id: None,
                pending_prompt: Some("old".to_string()),
                metadata: metadata.as_ref().map(|value| value.to_string()),
                conversation_id: Some(format!("c-{id}")),
                project_location_id: None,
            };
            create_project(&self.connection, &project, 1).expect("源项目")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.data);
        }
    }

    fn source(name: &str, metadata: Option<Value>) -> ProjectRow {
        ProjectRow {
            id: "source-1".to_string(),
            name: name.to_string(),
            skill_id: Some("skill-a".to_string()),
            design_system_id: None,
            pending_prompt: Some("old".to_string()),
            metadata,
            custom_instructions: None,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn copy_name_follows_upstream() {
        let project = source("Landing Experiment", None);
        assert_eq!(
            normalize_copy_name(None, &project),
            "Landing Experiment Design System"
        );
        let project = source("Acme Design System", None);
        assert_eq!(normalize_copy_name(None, &project), "Acme Design System");
        assert_eq!(
            normalize_copy_name(Some("  Custom  "), &project),
            "Custom"
        );
    }

    #[test]
    fn design_system_like_matches_upstream_fields() {
        assert!(!is_design_system_like(&source("x", Some(json!({})))));
        assert!(is_design_system_like(&source(
            "x",
            Some(json!({ "kind": "brand" }))
        )));
        assert!(is_design_system_like(&source(
            "x",
            Some(json!({ "importedFrom": "design-system" }))
        )));
        assert!(is_design_system_like(&source(
            "x",
            Some(json!({ "brandDesignSystemId": "brand:1" }))
        )));
    }

    #[test]
    fn draft_body_keeps_upstream_blank_lines() {
        let body = build_design_system_body(
            "Demo",
            "Project Design System",
            "web",
            "note",
            "Company/product context: note\nAdditional notes: note\nnote",
        );
        assert!(body.starts_with(
            "# Demo\n\n> Category: Project Design System\n> Surface: web\n\nnote\n\n## 1."
        ));
        assert!(body.contains(
            "Describe the visual mood, product context, and the feeling this system should create.\n\nSource context: Company/product context: note Additional notes: note note\n\n## 2. Color\n"
        ));
        assert!(body.ends_with(
            "List visual and interaction choices the agent must avoid when generating with this system.\n"
        ));
    }

    #[test]
    fn pending_prompt_caps_visible_files_at_140() {
        let files = (0..145)
            .map(|index| format!("f{index}.html"))
            .collect::<Vec<_>>();
        let prompt = build_pending_prompt(
            &source("Demo", Some(json!({}))),
            "target",
            "user:demo",
            &files,
            &json!({}),
        );
        assert!(prompt.contains("- ...and 5 more files listed in context/source-context.md"));
        assert!(prompt.contains("\nAutonomy requirement:\n"));
        assert!(!prompt.contains("\n\nAutonomy requirement:"));
        assert!(!prompt.ends_with('\n'));
    }

    /// 成功路径：新项目、会话、文件、上下文、用户设计系统与 metadata 绑定齐全。
    #[test]
    fn copy_creates_design_system_project_and_files() {
        let fixture = Fixture::new("ok");
        let source_dir = fixture.projects.join("source-ok");
        std::fs::create_dir_all(source_dir.join("refs")).expect("源目录");
        std::fs::write(source_dir.join("index.html"), "<main>Real source</main>").expect("html");
        std::fs::write(source_dir.join("refs/brand.md"), "# Brand").expect("brand");
        std::fs::write(
            source_dir.join("index.html.artifact.json"),
            "{\"kind\":\"page\"}",
        )
        .expect("sidecar");
        let source = fixture.source(
            "source-ok",
            "Landing Experiment",
            Some(json!({
                "kind": "prototype",
                "baseDir": source_dir.to_string_lossy(),
            })),
        );

        let response = copy_project_into(
            &fixture.data,
            &fixture.projects,
            &fixture.connection,
            &source.id,
            &CopyInput {
                name: None,
                pending_prompt: None,
            },
        )
        .expect("复制成功");

        assert_eq!(response.project.name, "Landing Experiment Design System");
        assert!(response.design_system_id.starts_with("user:"));
        assert_eq!(
            response.project.design_system_id.as_deref(),
            Some(response.design_system_id.as_str())
        );
        assert!(response.copied_files.contains(&"index.html".to_string()));
        assert!(response.copied_files.contains(&"refs/brand.md".to_string()));

        let target_dir = fixture.projects.join(&response.project.id);
        assert_eq!(
            std::fs::read_to_string(target_dir.join("index.html")).unwrap(),
            "<main>Real source</main>"
        );
        assert!(target_dir.join("index.html.artifact.json").is_file());
        let context = std::fs::read_to_string(target_dir.join("context/source-context.md")).unwrap();
        assert!(context.contains("- Source project id: source-ok"));
        assert!(context.contains("- index.html"));
        assert!(context.contains("- refs/brand.md"));

        let metadata = response.project.metadata.as_ref().expect("项目 metadata");
        assert_eq!(metadata["kind"], "other");
        assert_eq!(metadata["importedFrom"], "design-system");
        assert_eq!(metadata["sourceProjectId"], "source-ok");
        assert_eq!(metadata["entryFile"], "DESIGN.md");
        let prompt = response.project.pending_prompt.as_deref().unwrap_or_default();
        assert!(prompt.contains("context/source-context.md"));
        assert!(prompt.contains("refs/brand.md"));

        let dir_id = response.design_system_id.trim_start_matches("user:");
        let meta = user_store::read_metadata(
            &crate::design_systems::user_root(&fixture.data),
            dir_id,
        );
        assert_eq!(meta["projectId"], response.project.id);
        assert_eq!(meta["status"], "draft");
        assert_eq!(meta["artifactMode"], "agent-managed");
        assert_eq!(
            meta["provenance"]["companyBlurb"],
            "Created from OpenDesign project \"Landing Experiment\" (source-ok)."
        );
        assert_eq!(
            meta["provenance"]["notes"],
            "Created from OpenDesign project \"Landing Experiment\" (source-ok)."
        );

        let listed = crate::design_systems::list_user_design_systems(
            &crate::design_systems::user_root(&fixture.data),
        );
        let entry = listed
            .iter()
            .find(|entry| entry.id == response.design_system_id)
            .expect("设计系统列表");
        assert_eq!(entry.source, "user");
        assert!(entry.is_editable);
        assert_eq!(entry.project_id.as_deref(), Some(response.project.id.as_str()));
    }

    /// 源项目缺失：404 语义，不创建任何目录。
    #[test]
    fn missing_source_is_not_found() {
        let fixture = Fixture::new("missing");
        let error = copy_project_into(
            &fixture.data,
            &fixture.projects,
            &fixture.connection,
            "ghost",
            &CopyInput {
                name: None,
                pending_prompt: None,
            },
        )
        .err()
        .expect("应当失败");
        assert!(matches!(error, CopyError::SourceNotFound));
        assert!(!crate::design_systems::user_root(&fixture.data).exists());
    }

    /// 已是设计系统项目：400 + 专用错误码。
    #[test]
    fn design_system_source_is_rejected() {
        let fixture = Fixture::new("already");
        let source = fixture.source(
            "brand-1",
            "Brand",
            Some(json!({ "importedFrom": "design-system" })),
        );
        let error = copy_project_into(
            &fixture.data,
            &fixture.projects,
            &fixture.connection,
            &source.id,
            &CopyInput {
                name: None,
                pending_prompt: None,
            },
        )
        .err()
        .expect("应当失败");
        let (status, code, _) = error.parts();
        assert_eq!(status, 400);
        assert_eq!(code, "PROJECT_ALREADY_DESIGN_SYSTEM");
    }
}
