//! MCP 工具执行器：把工具调用翻译成对本地守护进程的 HTTP 请求。
//!
//! 设计要点：
//! - **不自带业务逻辑**：MCP 进程不碰 sqlite、不读项目目录，只转发到 `127.0.0.1:<port>`。
//!   这样「网页里点出来的行为」和「agent 调出来的行为」只有一份实现。
//! - **错误形状对齐上游**：失败统一是 `{content:[{type:'text',text}], isError:true}`，
//!   文本里带 `daemon <status> on <url>: <detail>`，方便模型自己判断要不要重试。
//! - **项目参数解析**：接受 UUID、名字子串；省略时回落到 `GET /api/active`。

use serde_json::{Value, json};

/// 工具执行失败：带一句话说明，直接进 MCP 的 `isError` 文本。
#[derive(Debug)]
pub struct ToolError(pub String);

impl ToolError {
    /// 构造错误。
    fn new(message: impl Into<String>) -> Self {
        ToolError(message.into())
    }
}

/// 工具执行器：持有基地址与 HTTP 客户端。
pub struct ToolExecutor {
    base_url: String,
    agent: ureq::Agent,
}

impl ToolExecutor {
    /// 新建执行器。`base_url` 形如 `http://127.0.0.1:7456`。
    pub fn new(base_url: String) -> Self {
        // http_status_as_error(false)：把 4xx/5xx 也当普通响应，这样错误正文
        // （守护进程的 `{error:{code,message}}`）能原样带回给 agent。
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(std::time::Duration::from_secs(30)))
                .http_status_as_error(false)
                .build(),
        );
        ToolExecutor { base_url, agent }
    }

    /// 基地址（资源读取与错误文本里要用）。
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 发一次请求；返回 (状态码, 正文文本)。
    fn send(&self, method: &str, path: &str, body: Option<Value>) -> Result<(u16, String), ToolError> {
        let url = format!("{}{}", self.base_url, path);
        // 这里不能把 RequestBuilder 提成一个变量：带 body 与不带 body 是两个不同类型。
        let prepared = match (method, body) {
            ("GET", _) => self.agent.get(&url).call(),
            ("DELETE", _) => self.agent.delete(&url).call(),
            ("POST", Some(payload)) => self.agent.post(&url).send_json(payload),
            ("POST", None) => self.agent.post(&url).send_empty(),
            ("PUT", Some(payload)) => self.agent.put(&url).send_json(payload),
            ("PUT", None) => self.agent.put(&url).send_empty(),
            (other, _) => return Err(ToolError::new(format!("unsupported method {other}"))),
        };
        match prepared {
            Ok(response) => {
                let status = response.status().as_u16();
                let text = response
                    .into_body()
                    .read_to_string()
                    .map_err(|err| ToolError::new(format!("read {url} failed: {err}")))?;
                Ok((status, text))
            }
            Err(err) => Err(ToolError::new(format!("request {url} failed: {err}"))),
        }
    }

    /// GET 一个 JSON；非 2xx 转成带状态码的错误。
    fn get_json(&self, path: &str) -> Result<Value, ToolError> {
        let (status, text) = self
            .send("GET", path, None)
            .map_err(|err| ToolError::new(format!("{} (GET {path})", err.0)))?;
        if !(200..300).contains(&status) {
            return Err(ToolError::new(format!(
                "daemon {status} on {}{path}: {text}",
                self.base_url
            )));
        }
        serde_json::from_str(&text).map_err(|err| ToolError::new(format!("parse {path} failed: {err}")))
    }

    /// POST 一个 JSON；非 2xx 转成带状态码的错误。
    fn post_json(&self, path: &str, body: Value) -> Result<Value, ToolError> {
        let (status, text) = self.send("POST", path, Some(body))?;
        if !(200..300).contains(&status) {
            return Err(ToolError::new(format!(
                "daemon {status} on {}{path}: {text}",
                self.base_url
            )));
        }
        if text.trim().is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_str(&text).map_err(|err| ToolError::new(format!("parse {path} failed: {err}")))
    }

    /// 把项目参数解析成具体 id。省略时回落到「用户当前打开的项目」。
    fn resolve_project(&self, arg: Option<&Value>) -> Result<(String, Option<Value>), ToolError> {
        let wanted = arg.and_then(Value::as_str).map(str::trim).unwrap_or("");
        if wanted.is_empty() {
            let active = self.get_json("/api/active")?;
            if active["active"] == json!(true) {
                let id = active["projectId"].as_str().unwrap_or("").to_string();
                return Ok((id, Some(active)));
            }
            return Err(ToolError::new(
                "no project given and nothing is open in OpenDesign — pass project=<id or name> \
                 or ask the user to open a project in OpenDesign",
            ));
        }
        let listing = self.get_json("/api/projects")?;
        let items = listing["projects"]
            .as_array()
            .or_else(|| listing.as_array())
            .cloned()
            .unwrap_or_default();
        let needle = wanted.to_lowercase();
        // 先精确命中 id，再退到名字子串（与上游 resolveProjectArg 的顺序一致）。
        let exact: Vec<&Value> = items
            .iter()
            .filter(|item| item["id"].as_str().is_some_and(|id| id == wanted))
            .collect();
        let pool: Vec<&Value> = if exact.is_empty() {
            items
                .iter()
                .filter(|item| {
                    item["name"]
                        .as_str()
                        .is_some_and(|name| name.to_lowercase().contains(&needle))
                })
                .collect()
        } else {
            exact
        };
        match pool.len() {
            0 => Err(ToolError::new(format!("project not found: {wanted}"))),
            1 => {
                let id = pool[0]["id"].as_str().unwrap_or("").to_string();
                let resolved = json!({
                    "id": id,
                    "name": pool[0]["name"].clone(),
                });
                Ok((id, Some(json!({ "resolvedProject": resolved }))))
            }
            _ => Err(ToolError::new(format!(
                "project {wanted} is ambiguous ({} matches) — pass a full id",
                pool.len()
            ))),
        }
    }

    /// 取一个文件的项目内相对路径，返回 (路径, 额外元信息)。
    fn resolve_file(&self, project_id: &str, path: Option<&Value>) -> Result<String, ToolError> {
        if let Some(value) = path.and_then(Value::as_str).filter(|value| !value.is_empty()) {
            return Ok(value.to_string());
        }
        let active = self.get_json("/api/active")?;
        if active["active"] == json!(true) && active["projectId"] == json!(project_id) {
            if let Some(name) = active["fileName"].as_str() {
                return Ok(name.to_string());
            }
        }
        Err(ToolError::new(
            "no file path given and no active file in OpenDesign — pass path=\"...\"",
        ))
    }

    /// 执行一次工具调用，返回 MCP 的 `result`，或者一句错误文本。
    pub fn call(&self, name: &str, args: &Value) -> Result<Value, ToolError> {
        match name {
            "list_projects" => Ok(ok_content(self.get_json("/api/projects")?)),
            "get_active_context" => Ok(self.get_active_context()),
            "get_project" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let payload = self.get_json(&format!("/api/projects/{id}"))?;
                Ok(ok_content(with_extra(payload, extra)))
            }
            "list_files" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let payload = self.get_json(&format!("/api/projects/{id}/files"))?;
                Ok(ok_content(with_extra(payload, extra)))
            }
            "get_file" => self.get_file(args),
            "search_files" => self.search_files(args),
            "get_artifact" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let project = self.get_json(&format!("/api/projects/{id}"))?;
                Ok(self.bundle_artifact(&id, &project, args, extra))
            }
            "create_project" => {
                let body = json!({
                    "name": args["name"],
                    "id": args.get("id").cloned().unwrap_or(Value::Null),
                    "skillId": args.get("skill").cloned().unwrap_or(Value::Null),
                    "designSystemId": args.get("designSystem").cloned().unwrap_or(Value::Null),
                    // 外部 agent 就是用户面对的那个界面，不需要再套一层提问。
                    "skipDiscoveryBrief": true,
                });
                Ok(ok_content(self.post_json("/api/projects", body)?))
            }
            "delete_project" => {
                if args["confirm"] != json!(true) {
                    return Err(ToolError::new("confirm:true is required to delete a project"));
                }
                let (id, _) = self.resolve_project(args.get("project"))?;
                let (status, text) = self.send("DELETE", &format!("/api/projects/{id}"), None)?;
                if !(200..300).contains(&status) {
                    return Err(ToolError::new(format!("daemon {status}: {text}")));
                }
                Ok(ok_content(json!({ "deleted": id })))
            }
            "write_file" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let body = json!({
                    "name": args["path"],
                    "content": args["content"],
                    "encoding": args.get("encoding").cloned().unwrap_or(json!("utf8")),
                });
                let payload = self.post_json(&format!("/api/projects/{id}/files"), body)?;
                Ok(ok_content(with_extra(payload, extra)))
            }
            "create_artifact" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let body = json!({
                    "name": args["name"],
                    "content": args["content"],
                    "encoding": args.get("encoding").cloned().unwrap_or(json!("utf8")),
                    "artifactManifest": args.get("artifactManifest").cloned().unwrap_or(Value::Null),
                });
                let payload = self.post_json(&format!("/api/projects/{id}/artifacts"), body)?;
                Ok(ok_content(with_extra(payload, extra)))
            }
            "delete_file" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let path = encoder_path(args["path"].as_str().unwrap_or(""))?;
                let (status, text) =
                    self.send("DELETE", &format!("/api/projects/{id}/raw/{path}"), None)?;
                if !(200..300).contains(&status) {
                    return Err(ToolError::new(format!("daemon {status}: {text}")));
                }
                let payload = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "ok": true }));
                Ok(ok_content(with_extra(payload, extra)))
            }
            "list_skills" => Ok(ok_content(self.get_json("/api/skills")?)),
            "list_plugins" => Ok(ok_content(self.get_json("/api/plugins")?)),
            "list_agents" => {
                let payload = self.get_json("/api/agents")?;
                let include_all = args["includeUnavailable"] == json!(true);
                Ok(ok_content(filter_agents(payload, include_all)))
            }
            "start_run" => {
                let (id, extra) = self.resolve_project(args.get("project"))?;
                let mut body = json!({ "projectId": id });
                for key in ["prompt", "skill", "plugin", "agent", "model", "serviceTier", "requestId"] {
                    if let Some(value) = args.get(key).filter(|value| !value.is_null()) {
                        body[key] = value.clone();
                    }
                }
                if let Some(skills) = args.get("skills").filter(|value| !value.is_null()) {
                    body["skills"] = skills.clone();
                }
                if let Some(inputs) = args.get("inputs").filter(|value| !value.is_null()) {
                    body["inputs"] = inputs.clone();
                }
                let payload = self.post_json("/api/runs", body)?;
                Ok(ok_content(with_extra(payload, extra)))
            }
            "get_run" => {
                let run_id = args["runId"]
                    .as_str()
                    .ok_or_else(|| ToolError::new("runId is required"))?;
                Ok(ok_content(self.get_json(&format!("/api/runs/{run_id}"))?))
            }
            "cancel_run" => {
                let run_id = args["runId"]
                    .as_str()
                    .ok_or_else(|| ToolError::new("runId is required"))?;
                let payload = self.post_json(&format!("/api/runs/{run_id}/cancel"), json!({}))?;
                Ok(ok_content(payload))
            }
            other => Err(ToolError::new(format!("unknown tool: {other}"))),
        }
    }

    /// `get_active_context`：无前台时回 `{active:false, hint}`，让 agent 知道该让用户做点什么。
    fn get_active_context(&self) -> Value {
        let payload = match self.get_json("/api/active") {
            Ok(value) => value,
            Err(err) => return ok_content(json!({ "active": false, "hint": err.0 })),
        };
        if payload["active"] == json!(true) {
            return ok_content(payload);
        }
        ok_content(json!({
            "active": false,
            "hint": "Nothing is open in OpenDesign right now. Ask the user to open the project they mean, then retry (the active context expires ~5 minutes after the last interaction)."
        }))
    }

    /// `get_file`：按行切片返回正文，超出切片时附 `[od:file-window ...]` 标记。
    fn get_file(&self, args: &Value) -> Result<Value, ToolError> {
        let (id, extra) = self.resolve_project(args.get("project"))?;
        let path = self.resolve_file(&id, args.get("path"))?;
        let encoded = encoder_path(&path)?;
        let (status, text) = self.send("GET", &format!("/api/projects/{id}/raw/{encoded}"), None)?;
        if !(200..300).contains(&status) {
            return Err(ToolError::new(format!(
                "daemon {status} on {}/api/projects/{id}/raw/{encoded}: {text}",
                self.base_url
            )));
        }
        let offset = args["offset"].as_u64().unwrap_or(0) as usize;
        let limit = args["limit"].as_u64().unwrap_or(2000) as usize;
        Ok(ok_content(file_window(&text, offset, limit, extra)))
    }

    /// `search_files`：本地遍历文本文件做子串匹配（上游同样的语义：字面量、忽略大小写）。
    fn search_files(&self, args: &Value) -> Result<Value, ToolError> {
        let query = args["query"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ToolError::new("query is required"))?;
        let max = args["max"].as_u64().unwrap_or(200).min(1000) as usize;
        let pattern = args.get("pattern").and_then(Value::as_str).unwrap_or("");
        let (id, extra) = self.resolve_project(args.get("project"))?;
        let listing = self.get_json(&format!("/api/projects/{id}/files"))?;
        let files = listing["files"]
            .as_array()
            .or_else(|| listing["items"].as_array())
            .cloned()
            .unwrap_or_default();
        let needle = query.to_lowercase();
        let mut matches: Vec<Value> = Vec::new();
        for file in files {
            if matches.len() >= max {
                break;
            }
            let name = file["name"].as_str().or(file["path"].as_str()).unwrap_or("");
            if name.is_empty() || !glob_matches(pattern, name) || !is_textual(&file) {
                continue;
            }
            let Ok(encoded) = encoder_path(name) else {
                continue;
            };
            let Ok((status, text)) = self.send("GET", &format!("/api/projects/{id}/raw/{encoded}"), None)
            else {
                continue;
            };
            if !(200..300).contains(&status) {
                continue;
            }
            for (index, line) in text.lines().enumerate() {
                if matches.len() >= max {
                    break;
                }
                if line.to_lowercase().contains(&needle) {
                    matches.push(json!({
                        "file": name,
                        "line": index + 1,
                        "snippet": line.trim(),
                    }));
                }
            }
        }
        Ok(ok_content(with_extra(
            json!({ "matches": matches, "query": query }),
            extra,
        )))
    }

    /// `get_artifact`：把入口文件与它引用的同项目文件打成一个包。
    ///
    /// 引用解析只做上游的三类：HTML 的 `src`/`href`/`srcset`、JS 的 `import`/`require`、
    /// CSS 的 `url()`/`@import`；CDN 与 data URL 跳过，深度上限 3。
    fn bundle_artifact(
        &self,
        project_id: &str,
        project: &Value,
        args: &Value,
        extra: Option<Value>,
    ) -> Value {
        let include = args
            .get("include")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .unwrap_or("auto");
        let entry = args
            .get("entry")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| project["project"]["metadata"]["entryFile"].as_str().map(str::to_string))
            .or_else(|| project["metadata"]["entryFile"].as_str().map(str::to_string));
        let Some(entry) = entry else {
            return ok_content(json!({
                "error": "no entry file: pass entry=\"...\" or set the project's metadata.entryFile"
            }));
        };
        let read = |path: &str| -> Option<String> {
            let encoded = encoder_path(path).ok()?;
            let (status, text) = self
                .send("GET", &format!("/api/projects/{project_id}/raw/{encoded}"), None)
                .ok()?;
            (200..300).contains(&status).then_some(text)
        };
        let mut files: Vec<Value> = Vec::new();
        let mut queue: Vec<(String, usize)> = vec![(entry.clone(), 0)];
        let mut seen = std::collections::HashSet::new();
        let mut truncated = false;
        while let Some((path, depth)) = queue.pop() {
            if files.len() >= 200 {
                truncated = true;
                break;
            }
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(content) = read(&path) else {
                continue;
            };
            if include != "shallow" && depth < 3 {
                for reference in references_of(&path, &content) {
                    queue.push((reference, depth + 1));
                }
            }
            files.push(json!({
                "name": path,
                "content": content,
                "binary": false,
            }));
            if include == "shallow" {
                break;
            }
        }
        let mut payload = json!({
            "entry": entry,
            "include": include,
            "files": files,
            "truncated": truncated,
        });
        if include == "all" {
            let listing = self.get_json(&format!("/api/projects/{project_id}/files")).ok();
            if let Some(listing) = listing {
                payload["allFiles"] = listing;
            }
        }
        ok_content(with_extra(payload, extra))
    }

    /// `resources/list`：技能、设计系统、当前上下文（URI 命名空间沿用上游 `od://`）。
    pub fn list_resources(&self) -> Value {
        let scheme = crate::identity::RESOURCE_SCHEME;
        let mut resources = vec![json!({
            "uri": format!("{scheme}://focus/active"),
            "name": "Active OpenDesign context",
            "description": "The project/file the user has open in OpenDesign right now.",
            "mimeType": "application/json",
        })];
        if let Ok(skills) = self.get_json("/api/skills") {
            for skill in skills["skills"].as_array().cloned().unwrap_or_default() {
                let id = skill["id"].as_str().unwrap_or("");
                if id.is_empty() {
                    continue;
                }
                resources.push(json!({
                    "uri": format!("{scheme}://skills/{}/SKILL.md", urlencode(id)),
                    "name": format!("Skill: {}", skill["name"].as_str().or(Some(id)).unwrap_or(id)),
                    "description": skill["description"].as_str().unwrap_or(""),
                    "mimeType": "text/markdown",
                }));
            }
        }
        if let Ok(systems) = self.get_json("/api/design-systems") {
            for system in systems["designSystems"].as_array().cloned().unwrap_or_default() {
                let id = system["id"].as_str().unwrap_or("");
                if id.is_empty() {
                    continue;
                }
                resources.push(json!({
                    "uri": format!("{scheme}://design-systems/{}/DESIGN.md", urlencode(id)),
                    "name": format!("Design system: {}", system["title"].as_str().or(system["name"].as_str()).unwrap_or(id)),
                    "description": system["summary"].as_str().unwrap_or(""),
                    "mimeType": "text/markdown",
                }));
            }
        }
        json!({ "resources": resources })
    }

    /// `resources/read`：按 URI 取正文。
    pub fn read_resource(&self, uri: &str) -> Result<Value, ToolError> {
        let scheme = crate::identity::RESOURCE_SCHEME;
        let rest = uri
            .strip_prefix(&format!("{scheme}://"))
            .ok_or_else(|| ToolError::new(format!("unsupported resource uri: {uri}")))?;
        let text = match rest {
            "focus/active" => serde_json::to_string_pretty(&self.get_json("/api/active")?)
                .unwrap_or_else(|_| "{}".into()),
            other if other.starts_with("skills/") => {
                let id = other.trim_start_matches("skills/").trim_end_matches("/SKILL.md");
                let payload = self.get_json(&format!("/api/skills/{}", urldecode(id)))?;
                payload["skill"]["body"]
                    .as_str()
                    .or_else(|| payload["body"].as_str())
                    .unwrap_or("")
                    .to_string()
            }
            other if other.starts_with("design-systems/") => {
                let id = other
                    .trim_start_matches("design-systems/")
                    .trim_end_matches("/DESIGN.md");
                let payload = self.get_json(&format!("/api/design-systems/{}", urldecode(id)))?;
                payload["designSystem"]["designMd"]
                    .as_str()
                    .or_else(|| payload["DESIGN.md"].as_str())
                    .or_else(|| payload["body"].as_str())
                    .unwrap_or("")
                    .to_string()
            }
            _ => return Err(ToolError::new(format!("unknown resource: {uri}"))),
        };
        Ok(json!({
            "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }]
        }))
    }
}

/// MCP 成功回包：内容是一段 JSON 文本。
pub fn ok_content(payload: Value) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into()),
        }]
    })
}

/// MCP 失败回包。
pub fn error_content(message: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true
    })
}

/// 把「活动上下文回声」或「解析出的项目」合并进响应体（上游 `withActiveEcho`）。
fn with_extra(mut payload: Value, extra: Option<Value>) -> Value {
    let Some(extra) = extra else { return payload };
    if let (Some(target), Some(source)) = (payload.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    payload
}

/// 文件切片 + `[od:file-window ...]` 标记。
fn file_window(text: &str, offset: usize, limit: usize, extra: Option<Value>) -> Value {
    let lines: Vec<&str> = text.split('\n').collect();
    let total = lines.len();
    let start = offset.min(total);
    let end = (start + limit.max(1)).min(total);
    let slice = lines[start..end].join("\n");
    let mut notes: Vec<String> = Vec::new();
    if start > 0 || end < total {
        notes.push(format!(
            "[od:file-window offset={start} returnedLines={} totalLines={total}]",
            end - start
        ));
    }
    let mut payload = json!({ "content": slice });
    if !notes.is_empty() {
        payload["notes"] = json!(notes);
    }
    with_extra(payload, extra)
}

/// URL 路径分段编码：逐段转义，保留 `/` 分隔。
fn encoder_path(path: &str) -> Result<String, ToolError> {
    if path.trim().is_empty() {
        return Err(ToolError::new("path is required"));
    }
    Ok(path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(urlencode)
        .collect::<Vec<_>>()
        .join("/"))
}

/// 最小 URL 编码：只转义路径里会破坏请求的字符。
fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// URL 解码（只处理 `%XX`，足够应对我们自己生成的 URI）。
fn urldecode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 文件是否为文本类型（按 mime 判断，缺 mime 时按扩展名兜底）。
fn is_textual(file: &Value) -> bool {
    let mime = file["mime"].as_str().unwrap_or("");
    if !mime.is_empty() {
        return mime.starts_with("text/")
            || mime.contains("json")
            || mime.contains("javascript")
            || mime.contains("xml")
            || mime.contains("svg");
    }
    let name = file["name"].as_str().unwrap_or("");
    matches!(
        std::path::Path::new(name)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or(""),
        "html" | "htm" | "css" | "js" | "jsx" | "ts" | "tsx" | "json" | "md" | "svg" | "txt"
    )
}

/// 极简 glob：只支持 `*.ext` 与完全相等两种写法（上游也只用到这两种）。
fn glob_matches(pattern: &str, name: &str) -> bool {
    if pattern.is_empty() {
        return true;
    }
    match pattern.strip_prefix('*') {
        Some(suffix) => name.ends_with(suffix),
        None => name == pattern,
    }
}

/// 从文件正文里抽引用（HTML / JS / CSS 三类）。
fn references_of(path: &str, content: &str) -> Vec<String> {
    let base = std::path::Path::new(path)
        .parent()
        .map(|parent| parent.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let mut found: Vec<String> = Vec::new();
    let mut push = |reference: &str| {
        let trimmed = reference.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("//")
            || trimmed.starts_with("data:")
            || trimmed.starts_with('#')
            || trimmed.starts_with('/')
        {
            return;
        }
        let joined = if base.is_empty() {
            trimmed.to_string()
        } else {
            format!("{base}/{trimmed}")
        };
        // 归一化 `./` 与 `../`，避免同一文件被当成两个引用。
        let normalized = normalize_relative(&joined);
        if !found.contains(&normalized) {
            found.push(normalized);
        }
    };
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    match extension {
        "html" | "htm" => {
            for key in ["src=\"", "href=\"", "src='", "href='"] {
                let quote = if key.ends_with('"') { '"' } else { '\'' };
                let mut rest = content;
                while let Some(position) = rest.find(key) {
                    rest = &rest[position + key.len()..];
                    let value = rest.split(quote).next().unwrap_or("");
                    // srcset 用逗号分隔多个候选，逐段处理。
                    for candidate in value.split(',') {
                        push(candidate.split_whitespace().next().unwrap_or(""));
                    }
                }
            }
        }
        "js" | "jsx" | "ts" | "tsx" => {
            for key in ["from '", "from \"", "require('", "require(\""] {
                let quote = if key.ends_with('\'') { '\'' } else { '"' };
                let mut rest = content;
                while let Some(position) = rest.find(key) {
                    rest = &rest[position + key.len()..];
                    let value = rest.split(quote).next().unwrap_or("");
                    if value.starts_with('.') {
                        let with_ext = if std::path::Path::new(value).extension().is_some() {
                            value.to_string()
                        } else {
                            format!("{value}.js")
                        };
                        push(&with_ext);
                    }
                }
            }
        }
        "css" => {
            let mut rest = content;
            while let Some(position) = rest.find("url(") {
                rest = &rest[position + 4..];
                push(rest.split(')').next().unwrap_or(""));
            }
        }
        _ => {}
    }
    found
}

/// 归一化相对路径：消掉 `.` 与 `..`。
fn normalize_relative(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// `list_agents` 过滤：默认只留 available。
fn filter_agents(payload: Value, include_unavailable: bool) -> Value {
    let Some(items) = payload["agents"].as_array() else {
        return payload;
    };
    let kept: Vec<Value> = items
        .iter()
        .filter(|agent| include_unavailable || agent["available"] == json!(true))
        .cloned()
        .collect();
    let mut result = payload.clone();
    result["agents"] = json!(kept);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 路径切窗口：超出范围时带 window 标记，且行数正确。
    #[test]
    fn file_window_marks_truncation() {
        let body = file_window("a\nb\nc", 0, 2, None);
        assert_eq!(body["content"], json!("a\nb"));
        assert!(body["notes"][0].as_str().unwrap().contains("totalLines=3"));
    }

    /// 未截断时不产生噪音标记。
    #[test]
    fn file_window_without_truncation_has_no_notes() {
        let body = file_window("a\nb", 0, 10, None);
        assert_eq!(body["content"], json!("a\nb"));
        assert!(body.get("notes").is_none());
    }

    /// HTML 引用：相对路径按父目录拼接并归一化，CDN 与 data URL 跳过。
    #[test]
    fn html_references_are_relative_and_filtered() {
        let html = "<script src=\"./js/app.js\"></script><img src=\"https://cdn/x.png\"><img src=\"img/a.png\">";
        let references = references_of("pages/index.html", html);
        assert!(references.contains(&"pages/js/app.js".to_string()));
        assert!(references.contains(&"pages/img/a.png".to_string()));
        assert_eq!(references.len(), 2);
    }

    /// 引用自己的 `..` 要能回到上一层。
    #[test]
    fn references_normalize_parent_segments() {
        let html = "<link href=\"../css/site.css\">";
        let references = references_of("sub/index.html", html);
        assert_eq!(references, vec!["css/site.css".to_string()]);
    }

    /// glob 只支持 `*.ext` 与前缀通配。
    #[test]
    fn glob_matches_suffix_patterns() {
        assert!(glob_matches("*.jsx", "components/Hero.jsx"));
        assert!(!glob_matches("*.jsx", "index.html"));
        assert!(glob_matches("", "anything"));
    }

    /// 未知工具必须报错，不能静默返回空。
    #[test]
    fn unknown_tool_is_rejected() {
        let executor = ToolExecutor::new("http://127.0.0.1:1".into());
        assert!(executor.call("nope", &json!({})).is_err());
    }
}
