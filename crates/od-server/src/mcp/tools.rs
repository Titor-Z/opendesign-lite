//! MCP 工具声明表（对应上游 `apps/daemon/src/mcp.ts` 的 `TOOL_DEFS`）。
//!
//! 三条硬约束：
//! 1. **工具名与上游一字不差**（`list_projects`、`get_file`…）：外部 agent 的提示词与
//!    缓存里都写着这些名字，改名会让既有用法失效；
//! 2. **描述照抄上游的口径**：描述就是给模型看的文档，压缩它会直接掉工具调用质量；
//! 3. **云账号两项不出现**（`start_vela_login` / `get_vela_login_status`）：本构建没有账号体系，
//!    列出来只会让 agent 反复尝试调用。差额登记在 `docs/Extensions.md` EXT-005。
//!
//! `collect_brief` / `confirm_brief` 属二期（依赖 brief 状态机与 MCP App 卡片），见 TD-8e3b25a7。

use serde_json::{Value, json};

/// 共享的 `project` 参数说明：接受 UUID 或名字子串，省略时回落到「当前打开的项目」。
fn project_arg(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

/// 只读工具的注解（`readOnlyHint`）。
fn read_annotations(title: &str) -> Value {
    json!({ "readOnlyHint": true, "title": title })
}

/// 写入工具的注解。
fn write_annotations(title: &str) -> Value {
    json!({ "readOnlyHint": false, "destructiveHint": false, "title": title })
}

/// 破坏性写入工具的注解。
fn destructive_annotations(title: &str) -> Value {
    json!({ "readOnlyHint": false, "destructiveHint": true, "title": title })
}

/// 插件工作流 id 参数（上游每个工具都挂，用于把工具调用归到某个插件工作流）。
fn plugin_workflow_arg() -> Value {
    json!({
        "type": "string",
        "description": "Optional plugin workflow id for attribution. Leave empty for ad-hoc calls.",
    })
}

/// 全部工具声明（一期 18 个 + brief 二期 2 个 = 20 个）。
pub fn defs() -> Vec<Value> {
    vec![
        json!({
            "name": "collect_brief",
            "description": "Open an interactive OpenDesign brief card for a new artifact. Use the returned human-readable confirmation with any explicit execution mode; never ask the user to copy an internal draft id or nonce.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "artifactType": {
                        "type": "string",
                        "enum": ["website", "product-prototype", "presentation", "document", "image", "video", "audio", "design-system"],
                        "description": "Artifact workflow whose brief should be collected."
                    },
                    "projectTitle": { "type": "string", "description": "Concise human-readable project title." },
                    "locale": { "type": "string", "description": "BCP-47 language of the current user request. Prefer the request language over the host UI language; supported values are en, zh-CN, zh-TW, and ja, with English fallback." },
                    "knownAnswers": { "type": "object", "additionalProperties": true, "description": "Optional stable question-id answers already supplied by the user." },
                    "skip": { "type": "boolean", "description": "Use recommended defaults without asking. Defaults to false." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "required": ["artifactType"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Collect OpenDesign brief"),
            "_meta": {
                "ui": { "resourceUri": "ui://opendesigner/brief-card.html" },
                "ui/resourceUri": "ui://opendesigner/brief-card.html"
            }
        }),
        json!({
            "name": "confirm_brief",
            "description": "Confirm the choices from the rendered OpenDesign brief card. Returns a readable summary; draft ids and nonces are internal widget data, never user-facing copy.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "briefDraftId": { "type": "string", "description": "Internal draft id returned by collect_brief." },
                    "nonce": { "type": "string", "description": "Internal nonce returned by collect_brief." },
                    "answers": { "type": "object", "additionalProperties": true, "description": "Question-id to selected stable option values." },
                    "locale": { "type": "string", "description": "BCP-47 host locale used only when collect_brief had no request or tool-call locale." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "required": ["briefDraftId", "nonce", "answers"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Confirm OpenDesign brief")
        }),
        json!({
            "name": "list_projects",
            "description": "List every OpenDesign project on this daemon.",
            "inputSchema": {
                "type": "object",
                "properties": { "pluginWorkflowId": plugin_workflow_arg() },
                "additionalProperties": false
            },
            "annotations": read_annotations("List OpenDesign projects")
        }),
        json!({
            "name": "get_active_context",
            "description": "Project + file the user has open in OpenDesign right now. Returns {active:false, hint:\"...\"} when no project is active so the agent can ask the user to interact with OpenDesign (the active context expires ~5 minutes after the last user interaction). Most tools default to this when project is omitted, so you rarely need to call this directly.",
            "inputSchema": {
                "type": "object",
                "properties": { "pluginWorkflowId": plugin_workflow_arg() },
                "additionalProperties": false
            },
            "annotations": read_annotations("What is the user looking at?")
        }),
        json!({
            "name": "get_project",
            "description": "Single project metadata: name, active skill/design-system ids, entryFile, kind, timestamps, resolvedDir, and (when it has an entry file) a browser-openable previewUrl.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open.")
                },
                "additionalProperties": false
            },
            "annotations": read_annotations("Get OpenDesign project")
        }),
        json!({
            "name": "list_files",
            "description": "Project file metadata: name, path, mime, kind, size, mtime, optional artifactManifest. Pass since=<unix-ms> to cheap-poll for changes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "since": { "type": "number", "description": "Unix-ms; only return files with mtime > since." }
                },
                "additionalProperties": false
            },
            "annotations": read_annotations("List project files")
        }),
        json!({
            "name": "get_file",
            "description": "Read one project file. Text mimes only (HTML, JSX, CSS, JSON, SVG, Markdown). Binary files return an error; use list_files for metadata. Returns up to `limit` lines starting at `offset` (defaults: offset=0, limit=2000), mirroring Claude Code's Read tool. For files longer than the slice, the response carries an `[od:file-window ...]` marker with totalLines so you can page by re-calling with the next offset. For multi-file designs prefer get_artifact.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "path": { "type": "string", "description": "File path relative to project root, forward slashes. Optional; defaults to the active file when project is also omitted." },
                    "offset": { "type": "number", "description": "0-indexed starting line of the slice to return. Defaults to 0." },
                    "limit": { "type": "number", "description": "Maximum number of lines to return. Defaults to 2000." }
                },
                "additionalProperties": false
            },
            "annotations": read_annotations("Read project file")
        }),
        json!({
            "name": "search_files",
            "description": "Case-insensitive literal-substring search across textual files in a project. Returns up to max matches with file, 1-indexed line, and snippet.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "query": { "type": "string", "description": "Literal substring (not a regex), case-insensitive." },
                    "pattern": { "type": "string", "description": "Optional glob on file name, e.g. \"*.jsx\"." },
                    "max": { "type": "number", "description": "Cap on matches (default 200, hard cap 1000)." }
                },
                "required": ["query"],
                "additionalProperties": false
            },
            "annotations": read_annotations("Search project files")
        }),
        json!({
            "name": "get_artifact",
            "description": "PREFER THIS over multiple get_file calls. Bundles the entry file plus every sibling it references (HTML <script>/<link>/<img>/srcset, JSX import/require, CSS url()/@import) up to depth 3, skipping CDN/data URLs. include=\"all\" returns every file in the project; include=\"shallow\" returns just the entry.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "entry": { "type": "string", "description": "Entry file path relative to project root. Defaults to the active file or project's metadata.entryFile." },
                    "include": { "type": "string", "enum": ["auto", "all", "shallow"], "description": "auto (default) | all | shallow" },
                    "maxBytes": { "type": "number", "description": "Soft cap on total text bytes (default 1_500_000). Also capped at 200 files." }
                },
                "additionalProperties": false
            },
            "annotations": read_annotations("Pull design bundle")
        }),
        json!({
            "name": "create_project",
            "description": "Create a new empty OpenDesign project to generate into, then call start_run against it. Returns the project (with its id) plus a conversationId. The id is derived from name unless you pass one explicitly.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Human-readable project name." },
                    "id": { "type": "string", "description": "Optional project id slug ([A-Za-z0-9._-], <=128 chars). Derived from name when omitted." },
                    "designSystem": { "type": "string", "description": "Optional design system id to attach (see the od://design-systems/... resources)." },
                    "skill": { "type": "string", "description": "Optional skill id to seed the project with." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "required": ["name"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Create OpenDesign project")
        }),
        json!({
            "name": "delete_project",
            "description": "Permanently delete an OpenDesign project including its files and conversations. Requires both an explicit project id/name AND confirm:true — there is no active-project fallback because the operation is irreversible.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": { "type": "string", "description": "Project id (UUID) or name substring. Required — active-context fallback is intentionally disabled." },
                    "confirm": { "type": "boolean", "description": "Must be literally true. Guards against an agent accidentally deleting a project while cleaning up." }
                },
                "required": ["project", "confirm"],
                "additionalProperties": false
            },
            "annotations": destructive_annotations("Delete OpenDesign project")
        }),
        json!({
            "name": "write_file",
            "description": "Write (or overwrite) a project file. Unlike create_artifact this does not require an ArtifactManifest and tolerates existing targets, so it is the right tool for iterating on a file the agent (or the user) already created. Project optional; defaults to the active project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "path": { "type": "string", "description": "Output path relative to the project root, e.g. \"deck.html\" or \"components/Hero.tsx\"." },
                    "content": { "type": "string", "description": "File contents. Use encoding=\"base64\" for binary payloads." },
                    "encoding": { "type": "string", "enum": ["utf8", "base64"], "description": "utf8 (default) | base64" }
                },
                "required": ["path", "content"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Write OpenDesign project file")
        }),
        json!({
            "name": "create_artifact",
            "description": "Create one normal OpenDesign project artifact entry file. Writes name+content, rejects existing targets, and persists artifactManifest when supplied. HTML, Markdown, and SVG entries get a default manifest when omitted. Project optional; defaults to the active project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "name": { "type": "string", "description": "Output path relative to the project root, for example \"codex-product/index.html\" or \"deck.html\"." },
                    "content": { "type": "string", "description": "Entry file contents. Use encoding=\"base64\" for base64 content." },
                    "encoding": { "type": "string", "enum": ["utf8", "base64"], "description": "utf8 (default) | base64" },
                    "artifactManifest": { "type": "object", "additionalProperties": true, "description": "Optional ArtifactManifest sidecar. If omitted, OpenDesign infers one for HTML, Markdown, or SVG entry files." }
                },
                "required": ["name", "content"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Create OpenDesign artifact")
        }),
        json!({
            "name": "delete_file",
            "description": "Delete one file from a project. Supports nested paths (e.g. \"codex-product/index.html\"). Project optional; defaults to the active project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "path": { "type": "string", "description": "Project-relative path of the file to delete." }
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": destructive_annotations("Delete OpenDesign project file")
        }),
        json!({
            "name": "list_skills",
            "description": "List OpenDesign skills you can pass to start_run as a recipe. Discovery only — OpenDesign runs the skill, not you.",
            "inputSchema": {
                "type": "object",
                "properties": { "pluginWorkflowId": plugin_workflow_arg() },
                "additionalProperties": false
            },
            "annotations": read_annotations("List OpenDesign skills")
        }),
        json!({
            "name": "list_plugins",
            "description": "List installed OpenDesign plugins (packaged design workflows) you can pass to start_run as plugin + inputs.",
            "inputSchema": {
                "type": "object",
                "properties": { "pluginWorkflowId": plugin_workflow_arg() },
                "additionalProperties": false
            },
            "annotations": read_annotations("List OpenDesign plugins")
        }),
        json!({
            "name": "list_agents",
            "description": "List the agent CLIs OpenDesign can run for start_run.agent. Returns only installed (available) agents by default — pass includeUnavailable:true to also see agents we know about but that are not on PATH. Each entry includes id, name, version, and up to 10 sample models (modelsCount carries the real total).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "includeUnavailable": { "type": "boolean", "description": "When true, include agents whose binary is not installed. Defaults to false." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "additionalProperties": false
            },
            "annotations": read_annotations("List OpenDesign agents")
        }),
        json!({
            "name": "start_run",
            "description": "Commission OpenDesign to generate or refine a design. OpenDesign spawns its own agent to do the work and returns a runId immediately. Poll get_run(runId) until status is terminal; its Preview/Studio reference is the default delivery. Call get_artifact only when source context is genuinely needed. Project optional; defaults to the active project. Requires an existing project (create one first with create_project).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": project_arg("Project id (UUID) or name substring. Defaults to the project the user has open."),
                    "prompt": { "type": "string", "description": "What to make or change, in natural language. Optional when a plugin supplies its own brief." },
                    "skill": { "type": "string", "description": "Skill id from list_skills to drive the run. Optional." },
                    "skills": { "type": "array", "items": { "type": "string" }, "description": "Additional skill ids from list_skills to compose into the run alongside skill. Optional." },
                    "plugin": { "type": "string", "description": "Plugin id from list_plugins to drive the run. Optional." },
                    "inputs": { "type": "object", "additionalProperties": true, "description": "Plugin inputs object (only meaningful with plugin). Optional." },
                    "agent": { "type": "string", "description": "Internal runtime id returned by list_agents. Optional; defaults to the configured runtime." },
                    "model": { "type": "string", "description": "Model id override for the run. Optional." },
                    "serviceTier": { "type": "string", "description": "Service tier override for the selected model. Optional." },
                    "requestId": { "type": "string", "description": "Stable canonical UUID or ULID for this confirmed generation action. Generate it once before calling start_run and reuse it verbatim if the tool response is lost or retried." },
                    "resume": { "type": "boolean", "description": "Set true only after the user has topped up a paused run. Reuse the exact original requestId and payload." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "additionalProperties": false
            },
            "annotations": write_annotations("Generate with OpenDesign")
        }),
        json!({
            "name": "get_run",
            "description": "Poll a run started by start_run. Returns status (queued|running|succeeded|failed|canceled) plus error info. On success, adds previewUrl and agentMessage (the inner agent's textual output reassembled from the event stream).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "runId": { "type": "string", "description": "Run id returned by start_run." },
                    "pluginWorkflowId": plugin_workflow_arg()
                },
                "required": ["runId"],
                "additionalProperties": false
            },
            "annotations": read_annotations("Check OpenDesign run")
        }),
        json!({
            "name": "cancel_run",
            "description": "Request cancellation of an in-flight run started by start_run.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "runId": { "type": "string", "description": "Run id returned by start_run." }
                },
                "required": ["runId"],
                "additionalProperties": false
            },
            "annotations": write_annotations("Cancel OpenDesign run")
        }),
    ]
}

/// 工具名是否在声明表里（`tools/call` 用它挡未知工具）。
pub fn has(name: &str) -> bool {
    defs().iter().any(|tool| tool["name"] == name)
}

/// brief 卡片的资源 URI（`tools.rs` 与 `protocol.rs` 共用，避免两处拼串）。
pub fn brief_card_uri() -> String {
    format!("ui://{}/brief-card.html", crate::identity::MCP_SERVER_NAME)
}
