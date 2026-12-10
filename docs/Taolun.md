# 讨论记录

会议记录员口吻：陈述句、知识点式、重点提炼，剔除情感语句与语气词。
每条记录含 `TaolunID` 与 `TodoIDS[]`，与 `AGENTS.md` 进度看板互相追溯。

---

## TL20261210T042529 — 三平台桌面打包（Tauri 2 + GitHub Actions）

**议题**：功能已可正常使用，下一步用 Tauri 打包为三平台（Windows / macOS / Linux）桌面应用；确定产物形态、资源分发方式、CI 形态与公开仓库前置条件。

**结论（知识点）**

1. **三平台包无法在 Windows 上产出**。Tauri 不支持从 Windows 交叉编译 macOS（需 Xcode 与 SDK），Linux 需 `webkit2gtk` 环境。因此本地只用于 **Windows 迭代**，可信产物一律由 **GitHub Actions 矩阵**（`windows-latest` / `macos-latest` / `ubuntu-22.04`）生成。
2. **产物形态**：Windows `NSIS` 安装包（`installMode: currentUser`，装 `%LOCALAPPDATA%`，免 UAC）；macOS `dmg` 且为 `--target universal-apple-darwin`（一份 dmg 同时跑 Intel 与 Apple Silicon）；Linux `AppImage` + `deb`。不出 `msi`、不出 `rpm`、不出 `arm64`。
3. **「资源进包」有两种实现，语义不同**：`bundle.resources`（装进安装目录、随安装包分发、随升级替换）与编译期嵌入（`include_dir!`，单文件但 exe 200 MB+、每次改资源都重编译、增量更新极差）。本项目取 **`bundle.resources`**：`assets-vendor` 163 MB / 4804 文件 + `web-vite/dist` 39 MB + `assets-manifest.json` 全部进包，**运行时零网络取资源**。用户「资源必须随版本走」的诉求由安装包满足。
4. **resources 在安装后只读，已核实安全**：写盘只发生在 `<data>/plugins`（`plugin/installer.rs:52`）、`~/.codex/pets`（`codex_pets.rs:224`）、`<data>/*.db`；随包插件只做「扫描 + 内容摘要 + 注册进 DB」（`plugin/bundled.rs`），摘要为 `sha256(路径\0内容\0)`，**不含 mtime**，因此安装器改写 mtime 不影响幂等。
5. **GUI 进程的 PATH 是跨平台头号坑**。`local_mode.rs:240` 只读环境变量 `PATH`，`od-agent/runtime.rs:42` 直接用 `node`，`default_launcher()` 拼 `$HOME/.pi/agent/bin/pi-launcher.js`。macOS 从 Finder 启动时 PATH 仅 `/usr/bin:/bin:/usr/sbin:/sbin`，Linux AppImage 同理 → `pi`/`node`/编辑器全部「未安装」，聊天不可用。必须新增 `paths::effective_path()`（macOS 走 `/bin/zsh -lc`，Linux 走 `/bin/sh -lc`）并给子进程显式注入。
6. **资产路径必须脱离 CWD**。全仓 12 处 `"assets-vendor/..."` 是相对当前工作目录解析的（`http.rs:230/1329/1336/1411/1807`、`skills.rs:404`、`design_systems.rs:466`、`plugin/mod.rs:31/34/49`、`codex_pets.rs:24`），而安装后从开始菜单/Dock 启动时 CWD 不是资源目录。新增 `paths::asset_root()`（`OD_ASSET_ROOT` → 向上找 `project.config.toml` → CWD）统一解析，桌面壳把 Tauri `resource_dir()` 注入该变量。
7. **守护进程启动逻辑要从 `main.rs` 抽出**。桌面壳要「同进程起服务并拿到真实端口」，不能靠 spawn 子进程嗅端口；抽成 `od-server::daemon`（`DaemonConfig` + `serve() -> DaemonHandle`），`main.rs` 只留参数解析与 `mcp` 分支。
8. **窗口必须在服务 listen 之后创建**。`tauri.conf.json` 里的静态 `url` 会让窗口早于服务就绪开始加载，白屏竞态无法消除；改为 `setup()` 里先起守护进程、拿到真实端口、再用代码建窗口加载 `http://127.0.0.1:<port>/`。端口优先 `7456`，占用则取空闲端口（前端全同源相对路径，`UseEverywhereModal.tsx:465` 会把 `7456` 替换为真实 daemonUrl）。
9. **大小写敏感是 Linux 独有的失败面**。Windows/macOS 文件系统大小写不敏感，资源名不一致在开发期永不暴露；新增 `parity/check-case.mjs`（不依赖文件系统的大小写敏感比对）与 `parity/build-assets-manifest.mjs`（key 统一 `/`），三平台产出必须逐字节相同。
10. **CI 上的 vendor 依赖联接必须显式补**。`web-vendor/` 根无 `package.json`，其源码的裸导入只能靠 `web-vendor/node_modules → web-vite/node_modules` 的目录联接解析；`web-vite/dist` 与 `node_modules` 均不入库，CI 必须 `npm ci` + 建联接 + `npm run build`。
11. **仓库先公开后私有，分钟预算要按私有算**。公开仓库 Actions 不限额；私有仓库免费 2000 分钟/月且 macOS 按 10× 计费，三平台一次全量约 **175 计费分钟**（Win ~15 + macOS ~150 + Linux ~10）。因此：push/PR 只在 `ubuntu-22.04` 跑检查与 `cargo test`；出安装包只在 tag 与手动触发。
12. **公开仓库前置**：`tmp-ds/`、`tmp-rg/`、`tmp-replay-guard/` 三个 217 KB 测试库在索引里（已确认无 `sk-`/`apiKey` 痕迹），须移出并加 `.gitignore`；根缺 `LICENSE` 与 `README`。`web-vendor/LICENSE` 为 **Apache-2.0**，公开分发 + 派生修改需根 `LICENSE` + `NOTICE`（§4 标注来源与改动）。
13. **不签名、不出 RC**。Windows 未签名 → SmartScreen 提示写入 README；macOS 先 ad-hoc 签名 + README 给 `xattr -dr com.apple.quarantine`，`notarytool` secret 位留空备用；版本直接发正式版，不做 RC 流程。

**TodoIDS[]**：`TD-3c9d5b71-8a4e-4f02-b6d3-7e1c9a25f084`、`TD-b47e1d92-6c35-4a80-9f1e-2d5a8c3b7e60`、`TD-d1a84f37-5b92-4e6c-8a70-6f3e2c9b1d84`

**关联**：`docs/Desktop.md`（三平台安装/卸载/未签名提示/分钟预算）、`docs/LocalModifications.md`（资源根与数据目录的 `LM-xxx`）、`docs/Identity.md`（产品名/标识符单一来源延伸到 `tauri.conf.json`）。

---

## TL20261204T143000 — 设置页「将 OpenDesign 连接到编程助手」+ 身份命名（odr / opendesigner）

**议题**：设置页这一项目前不可用；同时要定下二进制名与 MCP 服务器名的归属。

**结论（知识点）**

1. **面板当前是坏的，不是「还没做」**。`SettingsDialog.tsx` 的 `IntegrationsSection` 挂载即请求 `GET /api/mcp/install-info`，`CodexInstallToggle` 请求 `GET /api/mcp/install/codex/status`，两者都落到 `http.rs` 的兜底 501，`logs/missing-calls.jsonl` 里 `install-info` 累计 20 次命中。表现是面板顶部报「无法连接到本地守护进程」、片段区空白、Codex 按钮因 `available === null` 整个不渲染。
2. **本项目没有 MCP 服务端**。`crates/` 内无任何 JSON-RPC/stdio 实现；`/api/mcp/servers` 是「OpenDesign 作为客户端连别人的 MCP」，与本次要做的「作为服务端被编程助手连」是两件事。上游对应物：`apps/daemon/src/mcp.ts`（3216 行 / 22 个工具）、`mcp-routes.ts`（408 行）、`mcp-install-info.ts`（68 行）。
3. **上游的 MCP 进程是同一次元二进制的 `mcp` 子命令**，不碰数据库，只包一层对 `127.0.0.1:<port>` 的 HTTP 调用；`install-info` 回 `{command, args, env, daemonUrl, webBaseUrl, platform, cliExists, nodeExists, buildHint}`，`args = [<cliPath>, 'mcp', '--daemon-url', …]`。
4. **服务器名不在 payload 里**。上游把 MCP 键名 `open-design` 写死在前端 6 处字面量（`claude mcp add-json`、`[mcp_servers.open-design]`、Cursor deeplink、VS Code / Zed 的 JSON 键）与 `CODEX_MCP_NAME`，`serverInfo.name` 另有 `SERVER_NAME` 常量。因此改名必须在**两端各有单一常量**，同时保持 `install-info` payload 与上游逐字段一致（契约纯净优先于前端纯净）。
5. **命名决定**：界面品牌保留 OpenDesign（i18n ×19 语言与全部文档不动）；CLI 二进制 `odr`（避开 POSIX `/usr/bin/od` 这个 octal dump 命令）；MCP 服务器名 `opendesigner`（同时用作客户端配置键与 `serverInfo.name`，避开与官方 `open-design` 键名互覆盖）。资源 URI 命名空间 `od://` 保持不动——它只出现在 MCP resource URI 里，改它收益为零、代价是上游 `instructions` 文本连带重写。
6. **`project.config.toml` 的边界**：它可作为 MCP 名、产品名、版本、默认端口、默认项目根的唯一来源（Rust 侧 `build.rs` 读它生成 `OUT_DIR/identity.rs`，前端 Vite 侧用 `parity/lib/identity.mjs` 手写极简解析读它注入 `define`），但 **Cargo 无法从外部文件读 `[[bin]] name`**，二进制名只能改 `crates/od-server/Cargo.toml`；一致性由 `parity/check-identity.mjs` 断言，不能宣称「改一处全生效」。
7. **工具范围**：上游 22 个工具中 `start_vela_login` / `get_vela_login_status` 依赖云账号，与 `rust/SURFACE.md` 的单机前提冲突，**不出现在 `tools/list`**（共 20 个），差额登记 `docs/Extensions.md`。`collect_brief` / `confirm_brief` 依赖 `mcp-brief.ts`（633 行内存草稿状态机）与 `mcp-apps/brief-resource.ts`（521 行 MCP App 卡片），单列二期。
8. **`get_active_context` 缺后端依赖**：上游走 `GET /api/active`，我们只注册了 `POST /api/active`，需按 `routes/active-context.ts` 的 `handleGetActive` 补读面。
9. **Codex 一键安装不做**：`POST/DELETE /api/mcp/install/codex` 保持 501，`CodexInstallToggle` 继续不渲染（是「按钮不出现」，不是「灰色不可用」）。
10. **文案口径**：只改 `zh-CN` + `en`（`settings.mcpBuildHint` 与 `use-everywhere` 里的 `od` / `pnpm tools-dev` / `apps/daemon/dist/cli.js`），其余 17 个语言保留上游兜底；因我们的 payload 永远带真实 `buildHint`，兜底文案几乎不显示。文案替换抽成可重跑脚本 `parity/brand-rewrite.mjs`，作为「上游同步后如何重放」的答案。
11. **文档要求**：本轮每一处本地化改动都要同时落三处——`docs/LocalModifications.md`（LM-xxx 台账）、源码 `// od-patch: LM-xxx` 标记、`docs/Extensions.md`（行为级偏离的完整理由）；身份类决策与「改名 checklist」单独写在 `docs/Identity.md`。

**TodoIDS[]**：`TD-4b7e1c92-3f58-4a06-9d21-8e5c0a3b7f14`、`TD-6c1a94f3-2d70-4b85-a3e9-9f47d1c6b802`、`TD-8e3b25a7-4c19-4f60-b8d2-7a39c5e1f074`

### 后续（2026-12-04 04:00）：从 `target/` 里跑出来的两个问题

1. **debug 与 release 装的是两个不同时间的构建**。实际产物：`target/debug/odr.exe`（含当日改动）与
   `target/release/od-server.exe`（**改名前的旧名产物**）。用户问“到底用哪个”时，答案不是靠猜目录，
   而是：开发/验收用 debug，性能脚本与发布用 release，MCP 片段用「正在运行的那个二进制自己」。
   修补：删掉旧名产物；`binaryPath(profile)` 缺失就报错（不再静默回落）；`check-identity.mjs`
   新增“扫 `target/*` 发现 `od-server` 就判红”，共 30 项。
2. **从 `target/release` 里双击 `odr.exe` 会“只有 API 可用”**。原因：`--static web-vite/dist`、
   `--data data` 是仓库根相对路径，却按当前工作目录解析。修补：服务端从可执行文件往上找
   `project.config.toml` 定出应用根，相对路径先相对应用根解析，安装布局下才回落 CWD；
   启动横幅同时打印数据目录与静态产物目录，缺静态产物时直接给构建命令。
3. **两个 exe 同名风格导致“敲错”**。根 crate 的提示词装配 CLI 原名 `opendesign-lite`，与
   `odr` 同目录且无参时只报 `missing subcommand`。修补：改名 `odr-prompt`（写入
   `project.config.toml` 的 `cli.promptBin`，`check-identity` 断言根 `Cargo.toml` 的 `[[bin]]` 一致），
   无参/未知子命令时打印用法并提示“要启动服务请用 `odr`”。

---

## TL20261204T020917 — 基于项目创建设计系统（design-system-copy）

**议题**：项目详情点击「基于此项目创建设计系统」报 `this endpoint is not implemented yet`。

**结论（知识点）**

1. **故障点是缺少路由**：前端 `state/projects.ts` 请求 `POST /api/projects/:id/design-system-copy`，Rust 服务未注册该路由，落到 `http.rs` 兜底 `not_implemented_response`，返回 501 + `NOT_IMPLEMENTED`。
2. **控制台里的 `postMessage` 报错来自沉浸式翻译扩展**：`content_main.js` 把沙箱 iframe 的 `location.origin`（`'null'`）当 `targetOrigin`，与本项目无关；预览 iframe 的 opaque origin 是安全设计，不加 `allow-same-origin`。
3. **上游语义**：`apps/daemon/src/routes/project/index.ts:4951` 先查源项目，拒绝已是设计系统的项目，创建 `user:<slug>` 设计系统，复制源项目全部文件，插入新项目与会话，写 `context/source-context.md`、生成 `pendingPrompt`，再把设计系统 `projectId` 指回新项目；任一步失败要整体回滚。
4. **设计系统存储**：用户设计系统在 `<data>/design-systems/<slug>/`，文件为 `DESIGN.md` + `metadata.json`；列表必须在内置目录之后追加 `user:` 条目，否则创建后前端设计系统面板取不到。
5. **成功响应含随机 id**：`app record` 无法逐字节回放成功路径，成功路径用 HTTP 集成测试钉字段与副作用；错误路径（404 / 已是设计系统 400）用 `app record` + `app replay`。
6. **目标目录固定走管理根**：上游 `ensureProject(PROJECTS_DIR, …)` 不经过项目位置；本地对应 `paths::managed_projects_root(data_dir)/<targetId>`，不读默认外部位置。

**TodoIDS[]**：`TD-ca4611e6-5155-4986-922c-cbd1f6470622`

---

## TL20261203T035612 — SPA 回退按上游源码重对齐 + 路由清单补漏

**议题**：上一轮把 SPA 深链登记为「架构差异」；用户要求用 rust-anything 补对齐，并列出右侧面板 6 步计划。

**结论（知识点）**

1. **上一轮的登记是错的**。上游有 `apps/daemon/src/static-spa.ts`：`GET/HEAD` + 排除 `/api`、`/artifacts`、`/frames`、`/_next` + `Accept` 为空/含 `text/html`/含 `*/*` 才回 `index.html`。我上次的探测没带 `Accept`，所以看到 404 `Cannot GET`，把对齐缺口误判成架构差异。
2. **上游对缺失静态资源并非 404**：`/assets/missing.js` 带 `Accept: */*`（浏览器的模块请求就是这个）会拿到 **200 + index.html**。H-04 那句「缺资源 404」与上游不符，按真值改。
3. **静态响应头也要对齐**：`cache-control: public, max-age=0`、`etag`、`last-modified`、`accept-ranges: bytes`；没命中时是 express 默认错页（`CSP: default-src 'none'` + `nosniff` + `Cannot GET <path>`）。
4. **录制可行性**：上游 `STATIC_DIR = apps/web/out`，在 `.gitignore` 内（构建产物，不改源码树）。拷入本仓 `dist/index.html` 即可让上游提供真实回退，`app record` 7 条 → `app replay` **6/6 pass**（未知 `/api/*` 一条按 SURFACE 政策保留 501，单列为已登记差异）。
5. **`bridge` 对 `static-spa.ts` 明确拒绝**：参数类型含函数成员（`get()`）与 `Express` 实例，工具原文是「a class or library type crosses as a plain JSON object」。因此该单元用 app 级逐字节回放 + Rust 单测作证据，不假装跑过 gate。
6. **路由清单漏收修正**：`parity/extract-routes.mjs` 只扫字符串路径，漏了正则字面量注册与 `app[m](…)` 方法循环。补全后清单 418 → **434**，新收 16 条，包括 `GET/DELETE /api/projects/:id/raw/*splat`、四条 `files/*splat/versions*`、`text-preview`、`powered`、`publish-public`、`share-plan`、`comment-identities/prepare`、`comment-sync-state`。**右侧面板的功能差距以这份清单为准**。

**TodoIDS[]**：`TD-d18c1c2e-7a91-4f52-9a44-6d2ee0a9c8c1`、`TD-6f2b0d54-3c1a-4e7b-9a10-2c5f0e7b1a44`

### 后续（2026-12-03 04:20）右侧面板 4–6 步落地

1. **③ `applyUrlPreviewBridgesToHtml`**：新 crate `od-preview-bridge`。桥脚本**不手抄**：`parity/extract-preview-bridges.mjs` 从上游运行时响应切块，`parity/verify-preview-bridges.mjs` 校验 scroll/selection/snapshot **3/3 逐字节一致**；注入顺序、marker 幂等、可见性守则、标题清洗均已移植。
2. **④ `injectCommentBridge`**：新 crate `od-comment-bridge`，用 `tsx` 跑上游 TS 源码抽取（7373 字节），开/关两态只差一个开关（抽取时校验）。
3. **⑤ 接入 `/raw`**：`odPreviewBridge`/`odMotionPreview` 已生效，实测三桥齐全且顺序正确；原先控制台三条 501 中的 `editors`/`open-in` 也已实现。
4. **⑥ 打开/编辑器**：`GET /api/editors` 与 `POST /api/projects/:id/open-in` 落地，`app record` 四条 case 全部 replay 通过；`resolvedPath` 用正斜杠拼接才能与上游逐字节一致。

**新教训**：桥脚本不能从源码静态拼——模板里的 `${…toString()}` 在运行时拿的是**编译后**函数文本（引号/类型都变了），只能取运行时真值。

---

## TL20261203T031421 — 深链 404：SPA 路由带扩展名被当成缺失资源

**议题**：用户报「项目页打开右侧资产预览后，刷新/直接打开
`/projects/:id/conversations/:cid/files/index.html` 打不开页面」，附控制台截图（大量
`Immersive Translate` 的 `postMessage: Invalid target origin 'null'`）。

**结论（知识点）**

1. **控制台报错与本项目无关**：`content_main.js` 是沉浸式翻译扩展的 content script，
   它把 `location.origin`（沙箱 iframe 下为 `'null'`）当作 `postMessage` 的
   `targetOrigin`，浏览器直接抛 `SyntaxError`。预览 iframe 的
   `HTML_PREVIEW_SANDBOX = 'allow-scripts allow-forms allow-downloads'` 不含
   `allow-same-origin`，这是**故意的隔离**（opaque origin 才能让产物碰不到
   `127.0.0.1:7456` 的同源接口）。加 `allow-same-origin` 属安全回退，不做。
2. **真正的故障是深链 404**：`od-shell::static_site::resolve` 的规则是「带扩展名
   且没命中文件 → `NotFound`」（H-04，防止把缺失 chunk 当页面送出去）。但前端 SPA
   路由把**文件名放在路径里**（`/projects/:id/files/index.html`），这条路径天然带
   `.html` 扩展名，于是被当成缺失资源回 404，页面变黑底 `not found`。
   `logs/static-miss.jsonl` 已留有该路径证据。
3. 判定规则修正：`resolve` 在扩展名判死之前，先看首段是否为**已知 SPA 路由前缀**
   （`projects`、`design-systems`、`marketplace`…）；是则回退 `index.html`，否则仍
   按 H-04 回 `NotFound`。`/assets/**` 不在前缀表里，缺失 chunk 仍然 404。
4. **预览永久骨架屏的真因**：`GET /api/projects/:id/workspace-scope` 原本回
   `{"scope":"unbound"}`（字符串），而契约
   `web-vendor/packages/contracts/src/api/projects.ts` 的 `ProjectWorkspaceScope` 是
   「可辨识联合」：`{ kind:'unbound', projectId, workspaceId:null, context:null }`。
   前端 `validScopeForProject` 校验不过 → 作用域当作未就绪 → `projectResourceAuthority`
   停在 `pending` → `FileViewer` 返回 `FileViewerLoadingSkeleton`，**不发任何 `/raw/` 请求**
   （网络面板里确实没有 `/raw/`，所以此前一直以为是 iframe 或沙箱问题）。
   修复后同一 URL 上 iframe 为 701×656 并渲染出咖啡店页面。
5. 复核方式：`parity/preview-check.mjs` 加载深链 URL，断言骨架屏消失、右侧 iframe
   尺寸 > 200×150、网络里出现 `/raw/index.html`，并用截图肉眼确认。
6. **补录（`rust-anything`）**：先用 `app record` 从上游 daemon
   （`D:/open-design/apps/daemon/dist/cli.js --headless --serve-web`）录下真实响应，
   再用 `app replay` 跑本仓 release 二进制：`project-workspace-scope-unbound` 与
   `project-workspace-scope-missing` **2/2 pass**。录制顺带改掉一处偏差——项目不存在时
   上游 `message` 是 `not found`，我们原来用的是 files 系列的 `project not found`。
   录制产物在 `spec/cases/http/`，清单在 `spec/cases/rust-anything.json`；
   `app record` 默认生成的 51 条 `trap-*` 已删（打的是未实现路由，只会抬高噪声）。
7. SPA 深链回退属**已登记的架构差异**：上游 `--serve-web` 在本仓不服务前端
   （`/`、`/projects/x`、深链实测全为 404 `Cannot GET`，fixture 见
   `spec/cases/http/spa-deep-link-upstream.json`）；本项目是纯静态 SPA，必须回退。
   登记在 `rust/REPLAY.md`，不做成“已对齐”。

**TodoIDS[]**：`TD-d18c1c2e-7a91-4f52-9a44-6d2ee0a9c8c1`、`TD-1f5f8f6c-6f0c-4a5c-9f4b-6a2a3d8a6a01`

---

## TL20261202T200000 — 三个界面 bug 的上游取证与修复

**议题**：用户报三个 bug——删除项目无效、项目页频繁白屏、agent 自认「编程助手在做当前项目」。
用户同时指出：此前对齐状态有大量水分，未按 rust-anything 流程逐步审查。

**结论（知识点）**

1. 方法错误要认：三个 bug 我都先在**我们的代码里猜**，而不是先读**上游怎么做的**。
   正确的顺序是上游 → 录制 → 实现 → replay。
2. Bug1 删除无效（上游 `routes/project/index.ts:5626`）：上游 `DELETE /api/projects/:id`
   流程是「项目不存在 → 404 PROJECT_NOT_FOUND → 先 `cancelRunsOwnedBy` 停掉运行中的 agent
   （否则子进程孤儿继续计费写已删目录，#5468）→ `DELETE FROM projects` 硬删行
   → `removeProjectDir` 删目录 → 返回 `{ok:true}`」。我们**根本没注册 DELETE 路由**，
   fallback 返回 501，前端自然删不掉。已录制的 `delete-project-missing` 用例证实上游 404 形状。
3. Bug2 白屏：浏览器级复现在本机不可行（无 Edge/Chrome）。改为逐个检查项目页高频 501
   端点的**前端消费方是否未捕获异常**：`fetchLiveArtifacts`/`loadTabs` 都有 catch，安全；
   `fetchPreviewComments`（comments 端点）与 tabs 写副作用是未实现但页面会调的面。
   同时 `GET /api/projects/:id/tabs` 上游是纯本地 sqlite 读写（`tabs` + `tabs_state` 两张表），
   属于「该有但没做」，不是「不做」。
4. Bug3 agent 自认编程助手（上游 `runtimes/chat-prompt-inputs.ts`）：上游发给 agent 的
   正文是**组装出来的**：`# Instructions (read first)` + daemonSystemPrompt（OpenDesign 核心
   策略 + skill + craft + 设计系统，经 `composeDaemonSystemPrompt` 组装）`+ # User request
   + 用户文本`。我们直接把前端原文丢给 pi——没有任何 OpenDesign 系统提示词，pi 用自己的
   默认人设，当然说自己是编程助手。这不是提示词资产缺失（golden 逐字节已有），是
   **没有接线**：od-core/od-assets 的组装结果从未进入 run 链路。
5. 「水分」的整改口径：`rust/ACCEPTANCE.md` 的三种证据口径表已存在，本次继续执行——
   所有新端点按「先 record（上游真值）→ 实现 → replay/diff」走，服务层已录制的按
   `spec/cases/rust-anything.json` 的 record/replay 形态验收。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T270000 — 预览空白：`/raw/` 未实现（认知修正）

**议题**：右侧预览窗看不到页面效果，控制台反复 501 `GET /api/projects/:id/raw/index.html?v=…`。

**结论（知识点）**

1. **认知修正**：预览 iframe 读的是 **`/api/projects/:id/raw/<path>`**，不是我们已有的
   `/files/:name/preview`。之前只实现了后者，所以面板能列文件、但永远渲染不出内容。
2. 上游 `/raw/` 是**项目文件服务器**（`routes/project/index.ts:7147`），实测（fixture 见
   `spec/cases/http/raw-*.json`，由 `parity/raw-capture.mjs` 从真实上游 daemon 录制）：
   * 未知项目 404 `PROJECT_NOT_FOUND`；文件缺失 404 `FILE_NOT_FOUND`（带 ENOENT 文案）；
   * `Cache-Control: no-cache` + `ETag` + `Last-Modified`；
   * **只有 `If-None-Match` 会 304**（实测 `If-Modified-Since` 仍回 200）；
   * **不支持 Range**（实测 `Range: bytes=0-9` 仍回整块 200）；
   * `Origin: null`（srcdoc / 沙箱 iframe）→ `Access-Control-Allow-Origin: *`；
   * 穿越路径（`../../etc/passwd`）由路由/文件解析回 404。
3. **多文件预览**：相对引用（`./style.css`、`./img.svg`）天然可用——因为 iframe 的基址
   就是 `/raw/…`，同目录资源会自动拼到 `/raw/` 下；我们只需把任意路径当静态文件正确地
   回（MIME 齐），不需要重写相对 URL。
4. **Vite 目录特例**：HTML 里出现 `<script type="module" src="/src/…">` 时，上游改送
   同目录 `dist/index.html`，并把 `href|src="/assets/` 重写成 `dist/assets/`（已实测确认）。
5. 未做（登记）：`odPreviewBridge` 的注入脚本（滚动/选中/截图/沙箱守卫）、
   `rewriteWorkspaceScopedHtmlAssetUrls`（工作区团队资源 URL）、Range 多区间。
6. 验证：`cargo test` **171 + 7 全绿**、clippy 0 警告、回放守卫 16/16（退出码 0）；
   真浏览器断言脚本 `parity/preview-check.mjs`：点开文件标签后 iframe 已挂载并渲染
   （322×181、srcdoc），截图可见咖啡店页面。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T260000 — 主链断在三处：丢历史、缺产物事件、events 501

**议题**：用户报（1）在项目里让 agent 做设计，它回「工作区为空、无法确定要继续什么」，
（2）右侧面板不显示做好的页面，（3）控制台 `projects/:id/events` 反复 501。
质问我是否真的用 rust-anything 做过对齐。

**结论（知识点，含自我纠正）**

1. 质问成立：rust-anything 我只用了 `analyze` 与 `app record/replay`，**没有**对任何单元
   跑过 `bridge → record → diff → gate`（仓内没有一份 `cases.jsonl`，`gate` 一次未过）。
   所以“已对齐”在核心链路上是手写测试支撑的，证据强度不足。
2. 「继续什么」的直接原因：上游 `composeChatUserRequestForAgent` 在**未续跑**时
   正文就是 `message`（整段 `## user`/`## assistant` 记录）；我们只用了 `currentPrompt`。
   于是每一轮对 agent 都是“第一轮”，它只能反问。
   修复：`compose_run_body()` 优先用 `message`，落库仍只存本轮输入。
3. 「右侧不显示页面」的直接原因：产物事件链没接。前端靠
   `artifact_focus`（SSE + 持久化）决定**当场打开什么**，靠 `producedFilesJson`
   决定**卡片归属**；我们两者都不写。
   修复：新增 `turn_events` 模块，把流式载荷累积成可落库事件
   （text/thinking/tool_use/status/usage），收尾解析 `<od-done key>` 与
   `<od-focus open/show>`，并写入 `events_json` / `produced_files_json`。
4. 产物推导：我们的 `PiEvent::ToolUse` 只有工具名、没有参数路径，所以本轮用
   **按 run 起始时间后的文件 mtime** 推导本轮产物（诚实近似），已在
   `rust/REPLAY.md` 登记；下一步应把工具入参（`tool_input`）也接进来。
5. `GET /api/projects/:id/events`：上游是 SSE（非法项目 404，合法项目先发 `ready`，
   后续推 `file-changed`）。我们回 501 → 前端无限重连（日志里十几次）。
   本仓先做 `ready` + 保持连接，`file-changed` 待接入文件监听。
6. `GET .../conversations/:cid`：上游**没有**这条 GET（只有 PATCH/DELETE），
   回 express 默认 HTML 404；我们改回 JSON 404（状态码一致）。
7. 真实两轮验证（免费模型）：
   * 第一轮：agent 给出计划（未写文件）；
   * 第二轮「继续」：**直接交付 `index.html`（29 KB）**，不再追问“继续哪个任务”；
   * `produced=yes`、项目文件接口列出 `index.html`、预览端点 200；
   * 浏览器探针：右侧面板出现 `index.html` 标签、控制台 **0 条 501**、无异常。
8. 尚未对齐（下一轮必须做，否则“绘制流程”仍不完整）：
   * OD Next 的 `<open_design_request_turn>` 信封（含 stage 与 `<od-done>` 契约）
     还没发，所以模型不会主动输出 `<od-done>` / `<od-focus>`，
     `artifact_focus` 实际仍靠我们自己推导；
   * `od-flow` 状态机（F-01…F-07）仍未接，阶段推进不可见；
   * `file-changed` 推送未接。

**TodoIDS[]**：`TD-991e3823-a9c2-421d-bc7e-854c637797d6`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T250000 — 默认项目根改 `~/opendesign`、原生选目录与四个空事实

**议题**：用户反馈（1）设置里「添加文件夹…」无效，（2）控制台五处 501，（3）要求默认目录统一为 `~/opendesign`。

**结论（知识点）**

1. 「添加文件夹…」失败的原因是 `POST /api/dialog/open-folder` 未实现：上游用它拉起
   **系统原生**文件夹选择器（`server.ts:2789`：macOS `osascript`、Linux `zenity`、
   Windows PowerShell + `FolderBrowserDialog`），成功回 `{path}`、取消回 `{path:null}`、
   跨源回 403 `Cross-origin requests are not allowed`（已录制）。
2. 设置页之前显示 `data\projects` 是因为 `--data` 是相对路径。数据目录与内置位置路径
   必须规范成绝对路径，否则「设置里看到的目录 / agent 的 cwd」永远对不上。
3. 默认根改为 `~/opendesign`（`OD_PROJECTS_DIR` 可覆盖，拿不到 HOME 时回退数据目录）。
   这是**有意的产品偏离**：上游把项目放在数据目录（`.od/projects`），单机版把它放到
   用户主目录，以便用户自己用文件管理器打开。
4. 改根必须迁移，否则老项目会「文件消失」。迁移三条硬约束：幂等、不覆盖、不阻断启动；
   成功后写回 `metadata.baseDir`。本轮启动日志实测「已迁移 1 个项目」。
5. 四个 501 的性质：`message-center-public` 的上游空态本身就是
   `{messages:[],nextCursor:null,unreadCount:0}`（与本地一致）；`connectors/discovery`
   与 `codex-pets` 上游有云端目录/内置资产，本地为空是由定位决定；
   `aihubmix/models` 是远程目录，回 `{models:[]}` 后前端会自动回退内置种子模型。
6. 删除目录必须加边界：只删「我们建过的」目录（位于管理根或已配置位置之下、且目录名
   等于 projectId）。否则 `baseDir` 指向用户真实工作目录时会跟着行一起被删。
7. 验证：`cargo test` 156 全绿、clippy 0 警告、回放守卫 13/13 预期差异（退出码 0）、
   首页探针 30 秒无异常且**控制台 0 条 501**；PowerShell `FolderBrowserDialog` 在 `-Sta` 下
   可创建（真实弹窗需人工点一次）。
8. 操作陷阱（上轮已记，本轮再次确认）：`app record` 会删掉不在本次 inputs 的文件；
   且**任何需联网的上游端点会把录制拖死**（`aihubmix/models` 就是），应单独登记为不可录，
   形状以 contracts 为准。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T240000 — 项目目录：默认位置、baseDir 与 cwd 提示

**议题**：agent 回「项目目录为空，无媒体服务凭证，用 SVG 代替图片」——用户判断是
（1）设置里不能设默认目录、（2）未对齐 OpenDesign 默认工程行为。两者均成立。

**结论（知识点，均以上游源码为依据）**

1. 上游项目目录由 `resolveProjectDir` 决定（`projects.ts:129`）：`metadata.baseDir`
   是绝对路径时就用它，否则 `<PROJECTS_DIR>/<id>`。我们之前写死 `<data>/projects/<id>`，
   所以「项目位置」永远不生效。
2. 上游配置面：`AppConfig.projectLocations:[{id,name,path}]` + `defaultProjectLocationId`
   （`contracts/.../app-config.ts:66`），端点 `GET/PUT /api/project-locations`
   （`project/index.ts:3233/3244`）。前端设置页 `ProjectLocationsSection.tsx` 一直存在，
   但我们的 `/api/app-config` 没有这两个字段、端点也 501，所以设置页是空的。
3. 非内置位置的目录规则是 **`<location.path>/<projectId>`**（`project-locations.ts:37`
   `locationProjectDir`），不是直接用该文件夹；建项目时写
   `baseDir + projectLocationId + importedFrom:'project-location'`。
4. **关键缺口在提示词**：上游把 `cwdReference = formatDesignFilesWorkspaceHint(cwd, files, folders)`
   拼在指令后（`server.ts:11992,13177`），文本包含「你的工作目录是 `X`」+ 现有文件/目录清单
   （40 目录/80 文件上限）。我们只发了「指令 + 用户请求」，agent 不知道往哪写，
   于是编造前提——「目录为空」一半是真（新项目本来就空），一半是缺了这段告知。
5. 名称/数量的复数与空目录文案（`No user-visible Design Files exist yet.`）都是契约的一部分，
   逐字节不对就会让 agent 对目录状态的描述漂移。
6. 真值来源：`parity/cwd-hint-harness.mjs` 从上游源码**切片**出该函数并执行，
   产出 `parity/cwd-hint-cases.json`（4 例：空目录/小项目/超上限/空 cwd），
   Rust 侧逐字节比对。切片而非 import 的原因：上游该文件顶层引用 `*.js` 后缀的 TS 模块，
   Node 的 transform-types 不做扩展名重映射。
7. Windows 细节：`canonicalize()` 返回 `\\?\C:\...`，而上游 Node `realpath` 不返回。
   直接落盘会把怪路径写进配置与提示词，所以统一去前缀（`normalize_absolute_path`）。
8. 端到端验证（真模型，免费模型）：
   * 思考里出现 `The cwd is given as D:/opendesign-lite/data/projects/cwd-check` → cwd 已送达；
   * 配 `defaultProjectLocationId` → 新建项目目录落在 `<location>/<id>`，`baseDir` 正确；
   * 让它建 `hello.html` → 真的写在外部目录，`/api/projects/:id/files` 能列出。
9. 操作陷阱：`rust-anything app record` 会**删掉不在本次 inputs 里的已录用例**（本轮
   一度把 delete-project-missing 与两个 share-state 用例删了）。以后每次录制必须
   把全量用例写进同一个 inputs 文件。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T233000 — 白屏的真正成因：缺失静态资源返回了 501

**议题**：用户反馈项目会话页「会自己白屏」。本次首次用真实浏览器（Chrome Dev + CDP）取证。

**结论（知识点）**

1. **工具缺口先补上**：本机无 Playwright，但有 Chrome Dev。新增
   `parity/page-probe.mjs`（CDP 直连：挂载标记 + 可见文本 + 异常/控制台采集 + 截图）
   与 `parity/page-dom-dump.mjs`（选择器侦察）。白屏这类问题**必须用浏览器验证**，
   curl 只能证明 HTTP 层通。
2. **白屏机制**：本仓把上游 Next 的 `dynamic()` 换成了手写 `import()`，只写了 `.then()`
   没有 `.catch()`。任何一次动态导入失败（旧页面引用已删 chunk、瞬时报错）都会停在
   loading 壳上——没有错误提示，就是白屏。已补：退避重试 → 会话内限流的硬刷新 →
   可读错误页。
3. **更深的错**：缺失的静态资源当时返回 **501 JSON**（全部非 `/api` 未命中都落到兜底
   501），而浏览器把 501 当模块加载失败，正好触发上面那条白屏路径。
   `ACCEPTANCE.md` 的 H-04 写着「缺资源 → 404」，**这条一直是假的**；已改为 404
   并加单测钉住，同时把静态缺失写进 `logs/static-miss.jsonl`（下次白屏有证据）。
4. **501 风暴**：会话页每轮轮询撞 13 个 501（`analytics/config`、`active`、
   `vela/status`、`plugins`、`media/config`、`composio/config`、`memory*`、
   `live-artifacts`、`collab/status`、`comments`、`media/tasks`、`github/open-design`）。
   按 SURFACE 规则一（事实上的「没有」→ 200 空形状）全部实现，同时补上
   `PATCH /api/projects/:id`（上游有，改名靠它）。
5. **修正自己引入的回归**：给 `messages/:mid` 只注册 GET 后，PUT 从 501 变成 405；
   `PATCH /projects/:id` 同理。已统一为「路径存在但方法未实现 → 501」，
   并把 PATCH 真正实现（改名已验证）。
6. **验证**：`cargo test` 130 全绿、clippy 0 警告；浏览器探针 26 秒观测：
   无异常、无白屏、**控制台零报错**；页面截图正常；改名 PATCH 往返一致。
7. **用户提供的关键证据**：白屏时控制台为 `React error #185`
   （Maximum update depth exceeded），栈是 `onSend → onRunEventId → Fmt → PUT .../messages/:mid 501`
   反复。定位到真正因果链：
   * 前端每收到一轮 run 事件就 `PUT .../messages/:mid` 落库；
   * 我们回 **501** → 前端重试（`setTimeout` 退避）→ 每次都 setState；
   * 连续 setState 超过 React 阈值 → #185 → 整页白屏。
   `GET /api/memory/events` 的 501 同理让 `EventSource` 无限重连。
8. **修复（真实现，不是绕开）**：
   * `PUT .../messages/:mid` 按上游语义实现（id 不匹配 400、会话不存在 404、
     `createOnly` 保留已存在行、合并写入、回 `{message}`）；
   * `GET /api/runs/:id` 实现（内存注册表 + 项目/会话索引，未知 run 404）；
   * `GET /api/memory/events` 改为常挂 SSE（不发事件），止住 EventSource 重连；
   * 纵深防御：`TooltipLayer` 重算封顶 + `main.tsx` 的 `CrashBoundary`，
     即使有其他未知震荡，也只会看到可读错误而不是白屏。
9. **验证**：真浏览器（Chrome Dev + CDP）实际发一条消息 + 悬停 tooltip，观测 90 秒：
   `ALIVE` 45 次、`BLANK` 0 次、`#185` 0 次、`PUT messages` 501 0 次；
   页面截图显示模型真的在一轮内向设计计划跑（1 分 05 秒）；
   控制台仅剩一条已预期的 404（上一进程遗留的旧 run id）。
10. **教训**：501 不只是「标记未实现」，它会让写路径重试，而写路径重试在线程里就是
   setState 风暴。**写端点（PUT/POST）未实现时对前端等同于服务故障**，必须优先真实现。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T220000 — 删除项目真正失败的位置：前端确认框的分享门禁

**议题**：上轮修完 `DELETE /api/projects/:id` 后，用户在界面点击删除仍报
「删除项目 出错了，请重试。」。

**结论（知识点）**

1. 上轮验收是**假验证**：只用 curl 打了后端端点，从没走过界面确认符。
   「接口通」不等于「功能可用」，门禁类 bug 必须用 UI 路径验证。
2. 真正卡住的是 `useProjectDeleteFlow.ts:43`：
   `shareReadStatus = target && !workspaceContext ? 'error' : status`。
   本构建没有工作区身份（`/api/workspace/directory` 返回空），于是确认框一打开
   就是 error 态：标题「删除项目」+ 描述「出错了，请重试。」，且删除按钮被禁用。
   用户看到的那行字就是这段代码。
3. 第二个前置：`GET /api/projects/:id/share-state` 我们返回 501。上游该端点是
   `collab-sync.ts:1797`，**先验工作区身份**，无身份回 409
   `WORKSPACE_IDENTITY_REQUIRED`（已用 `app record` 录制两份用例）。
4. 同一类门禁还出现在：批量删除（`useBatchProjectShareCount.ts`）与删 HTML 文件
   （`activeFileSharesBeforeDelete.ts`，无 context 直接抛错）。三处一起修。
5. 取舍：不引入虚拟工作区（会把项目列表改走 `/api/workspaces/:id/projects`，
   得不偿失），而是在本地构建把「无工作区身份」当成**零分享的事实**：
   share-state 返回 200 空形状（SURFACE 规则一），前端三处不再把「无身份」当故障。
   三处前端改动与上游逐行 diff 已核对，仅这三条，并全部登记为已登记差异。
6. 验证：`cargo test` 124 全绿、clippy 零警告、`app replay` 6/6 预期差异命中、
   页面旅程 43/43（新增 share-state 形状、删除成功、重删 404 五条断言）。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T210000 — 三个 bug 的修复验证（全部通过）

**议题**：上轮取证后的落地验证。

**结论（知识点）**

1. Bug1 删除：`DELETE /api/projects/:id` 落地后实测——首次删 `{ok:true}`，
   再删 404 `PROJECT_NOT_FOUND`（与录制形状一致）；删除前先取消该项目运行。
2. Bug2：`GET/PUT tabs` 200 往返一致（上游形状，快照优先于行表）；
   单条消息 `messages/:mid` 改回 404（上游本无此路由，501 语义错误）。
3. Bug3：系统提示词接线后真 agent 实测（免费模型）：问「你能帮我做些什么」，
   回复「你只要说清想做什么、给谁看、大概什么风格就行，其余我来推进」——
   OpenDesign 设计助手的口吻，不再自称编程助手。指令串由上游生成，
   与 plan 轮 golden 同源。
4. 教训：86KB 指令串进上下文后真模型一轮明显变慢（~40s 才出正文），
   这是上游行为（上游同样把整个 bundle 塞进每轮），不是回归；
   后续若做 resume/缓存，收益会更大。
5. 本轮新增单元测试：delete_project 两个、tabs 三个、cancel_for_project 一个、
   system_prompt 两个；od-server 120 tests 全绿，clippy 零警告。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261201T214000 — M2 是否对齐上游

**议题**：判断既有 `opendesign-lite` 的里程碑 2（plan → 自动 production）是否与 OpenDesign 上游一致。

**结论（知识点）**

1. 上游仓库确实存在于 `D:/open-design`，版本 0.27.3，commit `556ccc524a`。此前"上游不存在"的判断源于路径写法错误。
2. 对齐检查必须整段逐字节比对。仅比对 `assemble-prompt --head 1` 的首行会漏掉属性名、版本号与指令正文的漂移。
3. 实测出 6 处差异：`skill_name` 使用连字符而非下划线；`strategy_version` 误用 task profile 的版本号；comment-identity 指令为旧文案；bundle 尾部多一个换行；`applied_snapshot` 固定为 nil UUID 且无入参；生产轮为裸文本而非 request-turn 信封。
4. 生产轮的真实形态是 `<open_design_request_turn schema="open-design.od-next-request-turn/v1" stage="production" task_run_index="N">`，payload 为固定续跑指令加每轮 host protocol；上下文由同一个 native session 承载，不把计划正文拼回消息。
5. 每轮 host protocol 的真实标签为 `<od-done>`、`<od-next>`、`<od-focus>`；既有的 `<od-next-step>`、`<od-artifact-focus path="…">` 在上游不存在。`od-focus` 的语义属性为 `open` 与 `show`。
6. 修复后，plan 轮 bundle 为 87027 字节、生产轮消息为 7213 字节，与上游输出 diff 为空。
7. 真值生成需 `node --experimental-transform-types`；`--experimental-strip-types` 在 `canonical-xml.ts` 的参数属性处失败。

**TodoIDS[]**：`TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3`、`TD-991e3823-a9c2-421d-bc7e-854c637797d6`

---

## TL20261201T220000 — 项目初衷与范围校准

**议题**：确认项目目标与工具定位，纠正执行方向。

**结论（知识点）**

1. 项目初衷：用 Rust 重写 OpenDesign，以提升性能，使其可在老笔记本上运行；桌面壳用 Tauri 替换原有框架；能以 Rust 实现的部分优先用 Rust。
2. 项目核心由四部分组成：提示词、skill（含设计规范）、内部设计流程、评审流程。核心决定产出质量，且与所使用的模型无关。
3. 核心等价优先于代码风格；界面外观改动的价值低于核心行为一致性。
4. OpenDesign 主链用 `FORBIDDEN_POST_BUILD_SEMANTICS` 显式禁止后置评审，stage 契约固定为 discovery、plan、generate 三段，"写完即交付"。
5. 评审能力属于独立子系统 Design Jury（`apps/daemon/src/critique/`，3482 行），与主链零耦合。若把评审塞进 production 轮，会破坏主链行为。
6. rust-anything 是工具，提供三种能力：从上游取真值、逐单元对照、性能前后对比。项目目标不因工具的目录规范或审批流程而改变。

**TodoIDS[]**：`TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3`、`TD-991e3823-a9c2-421d-bc7e-854c637797d6`、`TD-85349048-f741-4c77-8842-43b37af0902a`

---

## TL20261201T221500 — 上游架构测绘

**议题**：测绘 OpenDesign 的技术分层与代码规模，定位性能瓶颈。

**结论（知识点）**

1. 分层与规模：桌面壳 Electron 41.3.0，39 文件 1.7 万行；Web UI Next.js + React，786 文件 46.3 万行；daemon 为 Node + HTTP/SSE + SQLite，787 文件 31.2 万行；核心 `packages/contracts/src` 169 文件 4.2 万行，另有 154 套设计系统、13 个 atom、15 个场景。
2. 仓库内不存在 Tauri 配置。
3. 打包分发形态有三类：源码开发（daemon + web sidecar + Electron）、打包桌面/无头（`apps/packaged`）、容器或 daemon 单进程（托管 `apps/web/out` 静态导出）。
4. `apps/web/next.config.ts` 在非 server 模式下启用静态导出；打包桌面版选择 `OD_WEB_OUTPUT_MODE=server`，即引入独立的 Next SSR sidecar 进程。
5. 启动开销来自三进程叠加：Electron 主进程、Web sidecar、Node daemon。该开销与核心逻辑无关，可在不动核心、不动界面的前提下先削减。
6. 仓库自带 Playwright e2e 与 vitest 测试，可作为换壳后的功能回归基线。

**TodoIDS[]**：`TD-65362cab-d42a-402a-923c-a44ceb5877b6`、`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`

---

## TL20261201T224500 — 迁移路线与优先级

**议题**：确定迁移阶段顺序、验收标准与风险控制方式。

**结论（知识点）**

1. 阶段顺序：M0 量化基线；M1 Tauri 换壳；M2 核心库 od-core；M3 设计流程状态机；M4 评审流程 Design Jury；M5 Rust 后端影子并行；M6 前端瘦身。
2. 排期理由：M1 的收益在一周内可测；M2 至 M4 承载核心等价，是长期工作；M5 与 M6 为收尾。
3. 每阶段设两道闸：行为闸（与上游真值 diff 全绿）与性能闸（M0 的三项数字不得变差）。改进手感但破坏一致性者回退。
4. 状态机迁移的重点在异常路径：计划未产出 marker、计划中向用户提问、回合被中断、native session 不可用时的冷启动续跑。重复顺境不构成验收。
5. 后端替换采用影子并行：同一请求同时发往 Node daemon 与 Rust daemon 并比对响应，一致率达到 100% 后再切换，不做整体替换。
6. 前端瘦身的技术前提是非打包版本身已支持静态导出，SSR 并非产品必需。

**TodoIDS[]**：`TD-65362cab-d42a-402a-923c-a44ceb5877b6`、`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3`、`TD-991e3823-a9c2-421d-bc7e-854c637797d6`、`TD-85349048-f741-4c77-8842-43b37af0902a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`、`TD-8e27ad34-84e0-4bed-afc6-f64923ca3918`

---

## TL20261202T010000 — 工程规范与文档体系

**议题**：确立项目文档结构、开发规范与进度追踪机制。

**结论（知识点）**

1. 主控文档为根 `AGENTS.md`，承载进度看板、讨论记录指针、认知修正、开发规范、发布记录指针、备注六节。
2. 讨论记录写在 `docs/Taolun.md`；发布记录写在 `docs/Release.md`；`CHANGELOG` 只保留最新版本。
3. 标识规则：`TaolunID` 为 `TL` 加时间戳，格式 `yyyyMMdd'T'HHmmss`；`TodoID` 为 `TD` 加 UUID。
4. 开发流程固定四步：先写讨论记录、再进计划中、完成后进已完成、验证并发版前进入已发布。
5. 开发规范共 21 条，其中中文注释、禁止中文标识符、公共能力独立模块为硬性要求；Rust 语境下以 `struct + impl + trait` 表达 OOP，以 `match` 表达 switch。
6. 进度只保留一份真相源。`rust/MAP.md` 与 `rust/DECISIONS.md` 保留为 rust-anything 工具产物与决策档案，并加指针指向 `AGENTS.md`。
7. 存在的偏离：既有 `rust/` 目录布局与 rust-anything 默认的"移植产物置于原仓库 `rust/` 之下"不同，原因是上游仓库作为只读参照基线不宜写入。

**TodoIDS[]**：`TD-c0a29991-b799-4eb9-970a-363d931e9da3`

---

## TL20261202T015000 — 文档入库决定

**议题**：确定 `AGENTS.md` 与 `docs/` 是否纳入版本库。

**结论（知识点）**

1. `AGENTS.md` 与 `docs/` 全量纳入版本库，不做忽略处理。
2. 因入库，文档内不得写入密钥、令牌等凭据，私有路径凭据同样不得写入。
3. 既有规范中"`AGENTS.md` 不应上传 GitHub"一条，按本条讨论作废处理；对外发布时改用公开仓排除的方式控制可见性，而非在本地忽略。
4. `.gitignore` 仅承担构建产物排除职责。

**TodoIDS[]**：`TD-a99ebb2b-5bf2-4cbe-8480-de73c3b64b3b`

---

## TL20261202T022000 — 工具链与上游运行环境确认

**议题**：确认本机能否运行上游 OpenDesign，作为 M0 性能基线的前提。

**结论（知识点）**

1. 本机 Node 版本为 v24.23.0，pnpm 版本为 12.25.1。
2. 上游版本约束：`.node-version` 为 `24`；`mise.toml` 指定 node `24` 与 pnpm `10.33.2`；`package.json` 的 `packageManager` 为 `pnpm@10.33.2`，`engines` 要求 pnpm `>=10.33.2 <11`。
3. 本地 pnpm 12.25.1 超出上游 `engines` 上界，不能作为安装工具；应通过 corepack 或 mise 使用仓库固定的 10.33.2。
4. 本机存在两份 Node 运行时：pnpm 自带的 `AppData/Local/pnpm/bin/node.exe` 与 pi 自带的 `AppData/Local/pi-node/current/node.exe`。同一 shell 内不同调用时机解析到不同版本，已观察到 v22.23.4 与 v24.23.0 并存。
5. 因第 4 条，所有真值生成与回放脚本应在开头打印 `process.version` 并写入记录，避免用错误版本生成基线。
6. 结论：M0 之前需要先准备可运行的上游环境，该动作单独登记为待办，不并入 M0 的测量步骤。

**TodoIDS[]**：`TD-7bd5d9b2-dac1-4c29-969d-14aa937345de`、`TD-65362cab-d42a-402a-923c-a44ceb5877b6`

---

## TL20261202T015517 — 包管理器可替换性

**议题**：确认上游锁定的 pnpm 版本是否构成硬约束，能否改用 bun。

**结论（知识点）**

1. 上游 `packageManager` 与 `engines` 固定 pnpm `10.33.2`，但该约束针对安装与发布流程，不构成运行行为的契约。
2. 本机已安装 bun 1.4.4，可作为替代安装器。
3. 上游将 `packages` 列表、`overrides`、`onlyBuiltDependencies`、`ignoredBuiltDependencies` 写在 `pnpm-workspace.yaml`，bun 不读该文件，需要在 `package.json` 声明 `workspaces` 并补上对应字段才能链接子包。
4. 因此 bun 路线需要一份工作副本，在上游仓库之外修改配置；上游仓库保持只读基线地位。
5. 行为真值由源码与 Markdown 资产生成，与安装器、依赖树无关；只有需要完整运行 daemon 与 UI 的场合，依赖解析差异才可能影响结果。
6. 风险点：`better-sqlite3`、`sharp`、`electron` 属于需要构建脚本的原生依赖，bun 与 pnpm 对它们的处理不一致，安装后需要验证能否真正启动。
7. 结论：TD-ENV 的验收条件为「能跑起 daemon 与 web」，安装器不作为验收条件；优先顺序为 corepack 启用 pnpm 10.33.2，失败时改用 bun。

**TodoIDS[]**：`TD-7bd5d9b2-dac1-4c29-969d-14aa937345de`

---

## TL20261202T020257 — 核心边界与能力层拆分定稿

**议题**：确定项目核心的准确边界、拆分口径与技术取舍规则。

**结论（知识点）**

1. 核心为四项关注点：提示词与规范资产、调度与控制、验收、评审。四项必须与上游一比一。
2. 体量实测：调度与控制为 `strategies/od-next/` 全部 24 文件 4627 行加 `task-store.ts` 1759 行；验收为 `run-write-evidence.ts` 66 行、`question-form-detect.ts` 24 行，加分散在 runtimes 层的交付有效性判定约 300～500 行；评审为 `critique/` 18 文件 3482 行与 5 个 canonical fixture。核心合计约 1.1 万行，不含提示词与规范资产。
3. 其余约 80 万行属于界面、打包、市场、媒体、多语言等外围，不在本期。
4. 技术取舍阶栞：纯 Rust → Rust + wasm → Rust 核心 + 极薄 JS 适配；Node/Bun 仅限构建期，发布物不含 `node` 与 `node_modules`；禁止 Node 常驻进程、Electron、Next SSR、napi 绑定。
5. 前端保留 React，由 Tauri 2 包 WebView 加载 Vite 静态产物；前端内部重计算走 wasm。
6. 媒体与文档管线（`ffmpeg`、`pptxgenjs`、`pdf-lib`、`remotion`）本期不做，将来以 Rust 库或外部二进制 sidecar 接入。
7. 上游运行环境准备降级：仅在需要跑上游 e2e 回归时执行，行为真值由 `parity/` 生成，不依赖上游常驻可运行。
8. 验收层在上游分散于多个文件，Rust 侧集中到 `od-verify`，行为一比一但结构不照拄，列为已知偏离。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3`、`TD-991e3823-a9c2-421d-bc7e-854c637797d6`、`TD-c6af8165-4f0a-4458-8f31-63336c5bdc96`、`TD-85349048-f741-4c77-8842-43b37af0902a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T023000 — 验收层第一批与字符串单位差异

**议题**：开始移植验收层，确认可独立验证的子集与移植陷阱。

**结论（知识点）**

1. `question-form-markup.ts` 的六个导出中，`scanQuestionForms` / `countRenderableQuestionForms` / `emittedRenderableQuestionForm` 依赖 `chatProtocolSkipRanges`，而后者又依赖 `od-card.ts`（514 行）；本批先移植不依赖这一链的部分。
2. 可独立验证的子集：开标签识别、正文可渲染性（JSON 语法含围栏与裸数组、旧式 `question-select`/`question-text` 子标签语法）、闭合标签查找。共 45 个 golden 用例。
3. JS 字符串下标是 UTF-16 码元，Rust 是 UTF-8 字节偏移。上游闭合标签查找返回下标，直接对拷会在非 ASCII 文本上错位（`İ` 占两个字节，上游返回 3，本实现返回 6）。Rust 侧统一按字节偏移，并在测试中区分“值一致”（纯 ASCII）与“是否找到”（含非 ASCII）。
4. 旧式子标签语法的正则使用了 `lastIndex` 重定位；移植时用 `captures_at(text, cursor)` 代替，语义等价。
5. `legacySelectOptionsAreRenderable` 的“前导文本只允许一次”规则容易被忽略：第二个非空文本段直接判为不可渲染。

**TodoIDS[]**：`TD-c6af8165-4f0a-4458-8f31-63336c5bdc96`

---

## TL20261202T024000 — 评审契约层与两个环境约束

**议题**：开始评审层迁移，确定首批单元与遇到的工具链限制。

**结论（知识点）**

1. 评审层的契约（角色、配置默认值、状态枚举、剧场语法剥离）在 `packages/contracts/src/critique.ts`，属纯数据与纯函数，适合先迁。
2. 默认配置实测：`enabled=false`、`maxRounds=3`、`scoreScale=10`、`scoreThreshold=8.0`、权重 designer 0 / critic 0.4 / brand 0.2 / a11y 0.2 / copy 0.2、`perRoundTimeoutMs=90000`、`totalTimeoutMs=240000`、`parserMaxBlockBytes=262144`、`fallbackPolicy=ship_best`、`maxConcurrentRuns=4`。
3. 配置校验含跨字段规则：`scoreThreshold <= scoreScale + 1e-9`，容差是故意保留的（整数 scale 遇到浮点误差仍算合法）。
4. Rust 的 `regex` 不支持 lookaround，而上游用零宽前瞻表达“标签名后必须紧跟空白、`/` 或 `>`”；改写为 `(?:[\s/][^>]*)?>`，语义等价，并以 `<PANELISTS>` 这类反例守住。
5. `contracts/critique.ts` 顶层 `import { z } from 'zod'`，在未安装依赖的对照环境里无法导入，因此该文件的 golden 无法生成；在 TD-ENV 完成前，契约层只能靠单测验证。
6. 剧场语法剥离的语义：只摘标记、不吞标记之间的字，仅 3 个以上连续换行被折成一段。

**TodoIDS[]**：`TD-85349048-f741-4c77-8842-43b37af0902a`、`TD-7bd5d9b2-dac1-4c29-969d-14aa937345de`

---

## TL20261202T031000 — 评分链对齐与 zod 依赖的处理

**议题**：移植 `scoreboard.ts` 并把上一轮无法生成 golden 的契约层补上验证。

**结论（知识点）**

1. `apps/daemon/src/critique/scoreboard.ts` 只有三个纯函数：`computeComposite`、`decideRound`、`selectFallbackRound`，是评审层最值得先钉住的部分。
2. 合成分语义：缺席角色的权重不记零，而是在在场角色间按比例重分配；无人打分或权重和小于 1e-9 → 0。
3. 收敛规则：`composite >= threshold - 1e-9` 且 `mustFix === 0` 才 ship；mustFix 一票否决。
4. 兜底：`ship_best` 取合成分最高、同分取轮次大者；`ship_last` 取最后一轮；`fail` 返回空。
5. `contracts/critique.ts` 依赖 zod 3.25.76（与上游 `packages/contracts/package.json` 同版），在 `parity/` 里装同一版本后即可导入；golden 因此从“只能靠单测”恢复为真实代码比对。
6. `CritiqueConfigSchema` 的 `cast` 有 `min(1)` 约束，Rust 側必须建模为字段并校验，否则空 cast 会漏判。

**TodoIDS[]**：`TD-85349048-f741-4c77-8842-43b37af0902a`

---

## TL20261202T040000 — 编排状态机的**搬法**

**议题**：`orchestrator.ts` 972 行里哪些必须搬、搬到哪里。

**结论（知识点）**

1. 那个文件里缠着三件事：拉子进程与解析流、打分与终局判定、写库与广播。「打分与终局判定」是纯的，也是唯一需要逐字节对齐的部分；子进程和 sqlite 是 I/O，应放在 `od-server` 用注入接，不应在 `od-jury` 里假实现。
2. 终局判定有六条路径：正常结束（有/无 SHIP）、取消、超时、子进程非零退出、子进程被信号杀、退化、内部错误。其中取消/信号/超时都要「把已完成的最好一轮带走」（`selectFallbackRound`），并额外补一条 `interrupted` 或 `failed`。
3. `<SHIP>` 不能直接广播。先扣下，用它声明的轮次去已闭合轮次里找；找不到就 `duplicate_ship` 告警并降级到兜底策略；找到就比一次合成分，偏差超 0.01 补 `composite_mismatch`，**但状态和分数用 daemon 算的**。
4. 编排器自己产生的告警（`composite_mismatch` / `duplicate_ship`）不重入解析器循环，只走一条路，否则会重复计数。
5. 棘轮 `ratchet.ts` 是纯函数，可以直提 golden（包括原因文案——它会被 operator 直接读到）；`(x*100).toFixed(0)` 与 Rust 的 `{:.0}` 在同值上一致。
6. 日期计算不能引第三方库：`isoDay` 是 UTC 日期，用 Hinnant 的 `civil_from_days` 自实现，14 行。

**TodoIDS[]**：`TD-85349048-f741-4c77-8842-43b37af0902a`、`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T070000 — 418 条路由与影子对跑基线

**议题**：用户要求把「392 条路由 + 影子」都做掉，先得出真实数字与机制。

**结论（知识点）**

1. 静态扫描 `apps/daemon/src` 得到的真实数字不是 392：**原始注册 420 处、去重后 418 条**（GET 179 / POST 188 / PUT 17 / PATCH 11 / DELETE 23）。以 `parity/routes.json` 为准。
2. 路由分布极度集中：`/api/projects` 107 条，其次 design-systems 23、plugins 22、memory 21、workspace 19。按域推进比按文件推进现实。
3. 「实现了」必须可证：只能以「有影子用例且影子对跑通过」为口径。当前 **2 / 418 = 0.5%**，难看但是真的。
4. 影子对跑的口径要严到字节：状态码、media type（去 charset）、响应体字节；JSON 体先键排序再比，否则键序差异成为噪声。
5. 覆盖率必须被测试钉住（`od-server/tests/coverage.rs` 断言 `total == 418` 且 `covered >= 基线`）：否则搬了一条忘写用例就会虚报；总数变化时测试直接红，逼人复核上游版本。
6. 产物端点的四个 404 不是一个消息：行不存在 / 跨项目 / 无产物（带 `currentStatus`）/ 越界或超限。合并成一个 404 更「干净」，但客户端就分不清该重试还是该报错。

**TodoIDS[]**：`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`


---

## TL20261202T050000 — 后端替换的真实体量

**议题**：第 9 步开工，先量一下“后端”到底有多大。

**结论（知识点）**

1. 上游 daemon 的 HTTP 面共 **392 条路由**（按注册语句计数），一步搬完不现实；必须先搬存储层，再按路由逐个影子对跑。
2. `critique_runs` 是评审层欠下的那笔账（第 8 步把持久化推给了后端），它的 DDL、状态白名单（8 个，含 `legacy` / `running`）、`rounds_json` 的两种编码（裸数组 / 带 `recoveryReason` 的信封）已一比一搬完。
3. 读老数据时**信封与裸数组都要能读**，坏 JSON 退化成空数组而不是报错——这是上游故意的降级，少这条历史对话就会 500。
4. 上游表带两个外键（`projects` / `conversations`），本地测试必须先把父表建上，否则插入直接被 sqlite 拒（这一点在单测里真的报错过）。
5. 下一个该定的不是“再搬多少路由”，而是**影子对跑的机制**：同一请求同时打 Node daemon 与 Rust 服务，比对状态码与响应体字节；没有这个机制，392 条路由无法证明一致。

**TodoIDS[]**：`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T061000 — 静态资源层为何要先搬

**议题**：换掉 Electron/Next 之后，前端“怎么被托管”成为新的行为面；先搬哪一块。

**结论（知识点）**

1. 静态资源解析是**可测的**，Tauri 窗口不是。先把 URL → 文件、MIME、回退策略这些纯逻辑搬完并用单测钉住，窗口接上才不会白屏。
2. Windows 上 `Path::new("/etc/passwd").is_absolute()` 是 **false**（有根但无盘符前缀），只判 `is_absolute` 会放行；必须同时判 `has_root`。
3. 路径穿越不能只看字面 `..`：`%2e%2e`、`%2f` 都绕得过。解出 `/` 或 `\` 应当直接判非法，而不是“解完再检查”。
4. SPA 回退要有边界：带扩展名的缺失资源要 **404**，不能回退成 `index.html`——否则 `app.js` 挂掉时前端会拿到一页 HTML 然后报莫名其妙的语法错。
5. 目录请求等价于该目录下的 `index.html`，与常见静态服务器一致。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`

---

## TL20261202T083000 — 418 条路由切成 112 批

**议题**：用户要求把 API 拆批，别再一条一条磨。

**结论（知识点）**

1. 按第二个路径段分域、域内按「读先写后」切，上限 12 条/批 → **112 批**（C01…C112）。读批先做：无副作用，影子对跑最容易钉死。
2. `/api/projects` 一个域就吃掉 7 批（读 3 批 + 写 4 批），这也是为什么先啃它。
3. 无作用域目录必须是「未被任何工作区认领」的子集（`NOT IN (SELECT project_id FROM workspace_projects)`），不是「全部项目」——否则匿名 curl 就能看到别人工作区的项目。
4. 「在等用户输入」的判定要**只看最新一条消息**：旧回合里问过、后来已经答过，不能还算在等。
5. 列表响应里 `workspaceId` 恒为 `null`：工作区绑定的项目根本不出现在这个目录里，不需要再查绑定表。
6. `status.updatedAt` 来自基状态；基状态没带时间时它就是 `null`，不要拿 `project.updated_at` 去填——那是项目更新时间，不是运行更新时间。

**TodoIDS[]**：`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`

---

## TL20261202T100000 — Vite 换壳：三个把构建卡住的真问题

**议题**：把上游前端（46 万行）搬进本仓库，用 Vite 取代 Next 壳，跑出第一份静态产物。

**结论（知识点）**

1. 上游 `apps/web/src` 里 `next/*` 的引用是 **0**，`"use client"` 只有 1 处——Next 只是外壳（`app/` 5 个文件）。换 Vite 的成本主要在依赖解析，不在代码。
2. **副本目录层级必须与上游一致**。`index.css` 有 `@import '../../../packages/components/src/styles.css'`；副本若把 `apps/web/src` 压成 `web/src`，相对路径就指到仓库外，构建报 `ENOENT: D:\packages\components\src\styles.css`。所以 vendor 里保留 `apps/web` 这一层。
3. **别名必须是目录前缀，且要一条通用规则覆盖全部 `@open-design/*`**：上游大量使用 `@open-design/contracts/analytics` 这类子路径；逐个包补别名会变成打地鼠（contracts → release → platform…）。最终写成 `^@open-design/([a-z][a-z0-9-]*)(/.*)?$` 一条正则。
4. **副本里的裸导入要能向上解析依赖**：给 `web-vendor/node_modules` 建一个指向 `web-vite/node_modules` 的目录联接（junction）即可，不必在每个包下装依赖。
5. **pnpm 12 会拦截 build script**（`ERR_PNPM_IGNORED_BUILDS`，esbuild 的 postinstall），`package.json` 里的 `pnpm.onlyBuiltDependencies` 已不再被读取，`pnpm-workspace.yaml` 也没在本场景生效。改用 **npm** 安装即通过。
6. 构建结果：3825 个模块，首次 13m46s，产物 360 文件 / 36.8MB；其中 `percentages-*.js` **15.28MB**（shiki 全语言包）。这是老笔记本上必须处理的一项——按需加载或裁剪语言集。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`、`TD-65362cab-d42a-402a-923c-a44ceb5877b6`

---

## TL20261202T113000 — 让服务真的跑起来：501 兜底、全表、同源静态

**议题**：步骤 11–13。目标是把「前端产物 + API + 一建全表」接到一个进程里，让采集清单有真实来源。

**结论（知识点）**

1. **未实现路由必须回 501，不能回空数组**。空数组看起来成功，前端会把「没实现」当成「没有数据」，问题被埋掉；501 + `NOT_IMPLEMENTED` 让缺失一眼可见，同时写进 `logs/missing-calls.jsonl` 成为待办清单。
2. **核心 DDL 不等于完整表结构**。上游 `migrate()` 的主 `db.exec` 只有 17 张表，而 `messages.run_status`、`conversations.session_mode` 这类列是后来用 **60 条 `ALTER TABLE ... ADD COLUMN`** 补的。只抄主 DDL，表就缺列——这个坑是测试 `key_columns_match_upstream` 抓出来的。
3. 补列必须**可重复执行**：上游用 `PRAGMA table_info` 判断后再 ALTER；Rust 侧简化成「执行，遇到 duplicate column name 就当已存在」，效果一致且少一次查询。
4. 静态托管与 API **同源**（同一个 7456 端口）：省掉跨域、省掉第二套端口，也让前端写死的 `127.0.0.1:7456` 直接可用。
5. 缓存策略要分开：带哈希的产物 `immutable` 长缓存，`index.html` 必须 `no-cache`，否则前端升级后用户拿到旧壳子去加载已删除的 chunk。
6. 实测（本机）：
   ```
   GET /                → 200 静态 HTML
   GET /api/projects    → 200 {"projects":[]}
   GET /api/nope       → 501 NOT_IMPLEMENTED（并写入采集日志）
   GET /projects/abc    → 200（SPA 深链回落）
   ```
   项目第一次有了「一条命令就能跑起来」的形态：`cargo run -p od-server`。

**TodoIDS[]**：`TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0`、`TD-65362cab-d42a-402a-923c-a44ceb5877b6`

---

## TL20261202T130000 — 「页面没有样式」的真正原因：Next 壳里藏着两件事

**议题**：用户反馈换 Vite 后页面无 CSS。排查结论：**不是 Tailwind 的问题**。

**结论（知识点）**

1. 整个 `apps/web/src` 里**没有任何 `@tailwind` / `@import "tailwindcss"` 指令**——Tailwind 4.3 只是 package.json 里的残留配置（postcss 插件装了但从未被用上）。样式全部来自普通 CSS 与 `*.module.css`。所以「加个 tailwind 插件就好了」是错误方向。
2. 真正缺失的第一件事：**`data-theme="light"`**。它由上游 `app/layout.tsx` 里一段内联 `themeInitScript` 在 React 挂载前写入，应用是**仅浅色**设计，大量规则以 `[data-theme='light']` 或「属性缺失」为条件书写。属性没写，等于整套主题规则不生效——看起来就是「完全没有样式」。
3. 第二件事：`layout.tsx` 还导入了 6 个我们漏掉的样式，并包了两层 Provider：
   `@excalidraw/excalidraw/index.css`、`src/styles/home/index.css`、
   `TestCampaignModal/HoverTouchpointOverlay/ProductionCampaignBadge/OnboardingWelcome` 四个 `.module.css`，
   以及 `I18nProvider` → `AnalyticsProvider` 的包裹顺序。
4. 因此 **Next 壳不能只换入口文件**：`app/layout.tsx` 承担了「根样式清单 + 主题初始化 + Provider 层级」三件事，取代它时必须逐条抄过来，否则就会以「样式丢失」这种难定位的方式体现。
5. 复现与回归：`node parity/smoke-served.mjs` 断言首页含 `data-theme`、CSS 可获取且 MIME 为 `text/css`。修复后 CSS 从 1103KB → 1626KB（补上的 home/module 样式 + excalidraw 373KB 单独一份）。

**TodoIDS[]**：`TD-384a1b3c-c46a-460f-a027-78e5f4cc378a`

---

## TL20261202T150000 — 真 agent 黄金旅程：3 秒、7/7

**议题**：用真实 pi（免费模型 XingChenAGI/Xing4.1-Preview）跑一次完整链路，验证
「spawn → 事件 → 过滤 → SSE → done」在真进程下成立。

**结论（知识点）**

1. 真 pi 一轮 3.0 秒、流 1567 字节，帧序列：
   agent.status, agent.usage, agent.thinking_delta, agent.text_delta, agent.done。
   正文就是模型回的 "OK"，truncated=false。
2. 之前手动录制花 75 秒是**录制脚本的问题**（只发一条命令后一直等），不是模型慢；
   走服务端这条路径时拿到 text 就够了，agent_end 立刻到。
3. 模型必须可从外部指定：服务端读 OD_PI_MODEL / OD_PI_THINKING，默认用 pi 自己的默认模型。
   黄金旅程必须钉死免费模型，否则一次回归就是一次扣费。
4. 截断判定的值域仍未有真实样本：这次是 stop（正常结束）。要证明 max_tokens / length
   哪个才是 pi 的截断值，得构造一次真实截断——不能靠猜，也就先不写死。

**TodoIDS[]**：TD-384a1b3c-c46a-460f-a027-78e5f4cc378a、TD-65362cab-d42a-402a-923c-a44ceb5877b6

---

## TL20261202T163000 — 写下「不做」这张表

**议题**：418 条路由里有大量属于砍掉的域；没有清单，每遇一个 501 都要重新犹豫。

**结论（知识点）**

1. 按域统计：projects 107、design-systems 23、plugins 22、memory 21、workspace 19、
   runs 16、library 15、connectors 12，其后是零散的 brand/mcp/skills/deploy/media 等。
2. 明确不做的域可归成六类：联云账号（workspace/connectors/amr）、分发（marketplace/deploy）、
   无人值守（routines/automation）、云存储（memory/media）、出站代理（proxy/xai）、
   遥测（analytics/metrics/observability）。它们不是「没做」，是「不做」。
3. 计价单位必须换：从「418 条覆盖多少」改成「页面所需调用是否全通」。
   分母错了，越努力越像在原地打转。
4. 不做的域一律 501，不做空数组占位——「没有数据」与「没实现」在前端是两种反应。

**TodoIDS[]**：TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0

---

## TL20261202T173000 — 纠正：「后端不是瓶颈」这句话说错了

**议题**：上一轮我写「为了老笔记本优化后端是错的方向」，等于否掉了用 Rust 替代
Node/Bun 的收益。用户质疑，复测后确认：**话说错了，数据也不支持原来那个说法。**

**结论（知识点）**

1. 实测（同一件事：返回常量 JSON）：Rust release 冷启动 128 ms、串行 1.66 ms/请求、
   并发 0.94 ms/请求；Node 24 是 7 ms / 1.07 / 0.47；Bun 1.4 是 6 ms / 0.79 / 0.33。
   **Rust 在单请求速度上没有优势。**
2. 但这个对比不等价：Rust 那条路径要加锁、查 sqlite、序列化行，另一边只返回常量。
   它只能说明固定开销量级，不能外推成「谁处理真实请求更快」。
3. 冷启动噪声很大（Node 首次 187 ms、热后 7 ms）；Rust 的 128 ms 主要是打开库 + 执行
   60 张表建表，不是运行时开销。
4. **换 Rust 的真正收益是四条**：运行时依赖消失（单 exe、无 node_modules）、
   内存可预测（无 GC，8–9 MB）、故障面小（无解释器、无原生模块 ABI）、启动路径确定。
   不是「更快」。
5. **首屏**由前端 JS 体积决定，与后端实现无关；换 Vite 减的是首屏，换 Rust 减的是
   进程与依赖。两件事收益落在不同指标上——此前混为一谈是错的。
6. 教训：把「我测到的这一项不是瓶颈」说成「这一类优化没意义」，是把局部结论当全局。
   以后涉及取舍的判断，先给指标，再给结论，且标明适用范围。

**TodoIDS[]**：TD-65362cab-d42a-402a-923c-a44ceb5877b6、TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0

---

## TL20261202T181500 — 主指标定为内存：实测 7 MB 基线

**议题**：确认「内存释放」才是重构的根本原因，并把指标顺序摆正。

**结论（知识点）**

1. 实测（release，`node parity/bench-memory.mjs`）：空闲 6.8 MB；200 次串行 API 后 7.0 MB；
   50 并发 ×3 拉 7.6 MB 入口 JS 后 9.0 MB；再空闲 3 秒仍 9.2 MB（未回落）。
2. 也就是说：**进程侧的全部成本是一个个位数 MB 的常数**，与请求量基本无关；
   这正是要换掉 Node/Bun 的原因——那边光运行时与依赖图就是几十上百 MB 的底噪。
3. 内存指标要立预算，否则会慢慢烂掉：空闲 ≤ 15 MB、峰值 ≤ 40 MB、结束后回落 ≥ 50%。
4. 四个已知会破坏预算的写法：静态文件整读、事件日志整段解析、SSE 无背压、
   sqlite page cache 未设上限。前三个是代码问题，第四个是配置问题。
5. 第 4 行「不回落」先记着不急着解释：可能是分配器保留、也可能是 sqlite 页缓存；
   没有证据前不下结论，但要加回落断言把它盯住。

**TodoIDS[]**：TD-65362cab-d42a-402a-923c-a44ceb5877b6

---

## TL20261202T190000 — 性能优化要先问「触发条件」

**议题**：内存指标刚立起来，我打算顺手把静态文件改流式、SSE 改有界。用户质疑：
这是否偏离进度、是否有意义。

**结论（知识点）**

1. 先算账：空闲 6.8 MB、峰值 9.2 MB，预算是 ≤15 / ≤40 MB，**余量 4 倍**。
   在为推演出来的风险写代码，而不是为实测到的问题写代码。
2. 推演的错在哪：把「7.6 MB × 50 并发」当成会同时驻留，实测只抬 2 MB；
   真实浏览器从 localhost 拉资源是逐个连接，不会并发抢同一个大文件。
3. 更要紧的是方向：我们省的 2 MB，在 WebView（50–200 MB）与前端产物（7.6 MB 入口 +
   8 MB 语言包）面前是噪声。要动内存，该动前端，不是后端。
4. 因此给性能工作立**触发条件**，写进 `rust/PERF.md`：静态流式（峰值 > 20 MB 才做）、
   SSE 有界（出现卡死连接才做）、page cache（库 > 100 MB 才做）。
   没测到就不动手。
5. 这条规则的真正作用不是省事，是防止「把局部余量当成问题」而挤占产品进度——
   当前产品进度的事实是：17 组接口仍是 501，页面打不开。

**TodoIDS[]**：TD-65362cab-d42a-402a-923c-a44ceb5877b6

---

## TL20261203T045621 — 资源详情页三条 501：都是本地读，不是云能力

**议题**：打开资源详情页，控制台三组 501：`/deployments`、`/comments/read?filePath=…`、
`/files/<name>/versions`；另有一串 `postMessage` 报错。要求逐条定性并补齐。

**结论（知识点）**

1. 三条 501 全部是**本地 sqlite / 本地文件读**，与 SURFACE 里「不做云部署」不是一件事：
   `GET /api/projects/:id/deployments` 只查本地 `deployments` 表（空表就回 `{"deployments":[]}`），
   不做任何 provider 调用。因此该补；`POST /api/projects/:id/deploy`（真发布）仍按 SURFACE 不做。
2. 本地库缺两张表：`project_comment_read_state(project_id, viewer_scope, last_read_at)` 与
   `project_comment_seen(project_id, viewer_scope, comment_id)`。缺表不是「无数据」，是查询直接失败，
   必须先补 DDL 再谈形状。
3. `comments/read` 有两种形状，取决于是否带 `filePath`：
   - 带：`{"projectId","filePath","seenCommentIds":[]}`（文件级，来自 `project_comment_seen` 与 `preview_comments` 联查）
   - 不带：`{"projectId"}`，只有已读标记存在时才多一个 `lastReadAt`
   项目不存在时回 **字符串**错误 `{"error":"project not found"}`，不是对象——与 `/files` 系列又不同，照抄。
4. `versions` 的历史存在**项目目录内的 `.file-versions/`**：目录名是 `sha256(fileName)` 前 24 位十六进制，
   里面 `manifest.json`（`schemaVersion: 2`，含 `entries[]` 与 `currentVersionId`）加每个版本一份
   `NNNN-<uuid>.html` 内容文件。清单损坏或缺失一律按空历史处理，不报错。
5. 该 GET 有**写副作用**：命中（未带 `?bootstrap=0`、文件存在、历史为空、调用方可写）时会合成一个
   `source: manual` 的基线版本「Version 1」。这是上游刻意行为（保证面板永远能看到当前版本），照抄；
   只读成员的场景由权限判定挡住，本地单用户恒可写。
6. `versions` 的错误形状三档：项目缺失 `404 PROJECT_NOT_FOUND`、非 `.html/.htm` `400 BAD_REQUEST
   "versions are only available for HTML files"`、文件与历史都没有 `404 FILE_NOT_FOUND`；
   路径里含 `.file-versions` 段直接按 `404 FILE_NOT_FOUND` 拒绝。
7. `GET /versions` 响应里的 `file` 是 Node `Buffer` 序列化结果
   （`{"type":"Buffer","data":[<字节>]}`），不是 base64、也不是字符串。前端只读 `name` 等元数据，
   但形状必须一致，否则 replay 逐字节对不上。
8. 控制台的 `Failed to execute 'postMessage' on 'Window': Invalid target origin 'null'` 与
   `[frame-bridge] register subscriber failed` 来自浏览器扩展（Immersive Translate 的 `content_main.js`），
   与预览 iframe（`srcdoc` + `sandbox`，origin 本就是 `null`）无关；本仓不做处理。

**TodoIDS[]**：TD-6a1d2f84-9c53-4b17-a8e0-3f5c7b92d4e1、TD-7c3e5a90-1d64-4f28-b7a2-9e0c4d8b6f15、TD-8d4b6f27-3a95-4c1e-9b73-2f0a5c8e1d46

---

## TL20261203T053308 — 范围纠正：工具只是标尺，四域从「不做」改判为「要做」

**议题**：上一轮修三条 501 时，把验收工具当成了需求来源（重录 35 条用例、开改
`kind`/`mime` 与 `artifactManifest`，并用 `app_drift` 的 `port regression` 反推范围）。
用户指出：工具只负责拆分与验收；做什么由人定。同时裁定工作区/媒体/记忆/市场
a**要做**，发布不做。

**结论（知识点）**

1. **工具定位**：rust-anything MCP = 拆分任务 + 单步验收证据；`1:1`/`port regression`
   只能说明「与上游不同」，是否可接受看 `AGENTS.md`/`rust/SURFACE.md`/`docs/Extensions.md`。
   已写入 `AGENTS.md` §4「工具定位」与 `rust/DECISIONS.md` ADR-014。
2. **本轮真实范围**：只有 `TL20261203T045621` 的三条 501；`kind`/`mime`、`artifactManifest`
   、`mtime` 精度属于技术债，必须单独立项（影响 `/files`、`/raw`、`/versions`）。
3. **资产不是差异来源**：上游的 `design-systems/`、`design-templates/`、`prompt-templates/`、
   `skills/`、`craft/` 是仓库顶层并列目录，运行时读取（`OD_*_ROOT` 可覆盖），无统一 assets 目录。
   我们已统一到 `assets-vendor/`（`parity/sync-assets.mjs` 同步）；逐文件 SHA-256 比对
   `design-systems`：**0 个内容差异**，缺的 458 个文件全是媒体（设计上跳过）。
   所以那几条红项是**代码问题**：swatches 取值、design-templates 嵌套条目（13 条
   `parent:variant`）、prompt-templates/skills 过滤、projects 条数（环境）。
4. **市场可以浏览云端**：官方目录=`plugins/registry/`（2 文件 / 0.4MB / 478 插件）打包快照，
   离线可读；第三方市场走 `POST /api/marketplaces` + `/:id/refresh`（仅 https）。用户裁定：
   **允许联网**。
5. **记忆抽取的分层上游已有**：`memory-llm.ts::pickProvider` = 本地 CLI（与聊天同一 agent）
   优先 → provider 直连兜底 → 环境凭据。设置页的「与聊天一致（Pi）」就是这个语义。
   真正的缺口只有一处：`canUseLocalCliForMemory` 的 allowlist 没有 `pi`（`chatProtocolFromAgentId`
   **已含** `pi` → openai 协议族），所以选 Pi 时会静默退到 openai provider。
6. **本项目扩展**：把 `pi` 接进本地 CLI 抽取（allowlist + 一次性 headless 调用），
   属上游没有的能力，登记到 `docs/Extensions.md`（含回退方式）。
7. **记录工具陷阱**：`app record` 会用本次输入重写 `recorded` 并删除未列入的旧用例
   （包括未跟踪的新用例）。录制务必把新旧 `--inputs` 合并成一次调用；本轮已从
   `logs/cases-backup-20261203/` 恢复。

**TodoIDS[]**：TD-3f7e9c21-5b84-4d3a-9e17-6c2b8a4d5f03、TD-4a8d1e63-97c2-4b5f-8d30-1e6f5b9c7a24、TD-5b9e2f74-1a63-4c8d-9f21-3a7c6d0e8b45、TD-6c0f3a85-2b74-4d9e-a130-4b8d7e1f9c56、TD-7d1f4b96-3c85-4e0f-b241-5c9e8a2d6f37、TD-8e2a5c17-4d96-4f1a-c352-6d0b9e3a7f58

---

## TL20261203T065842 — 一轮消息被写两遍（输入与回答各渲染两次）

**现象**：桌面版发一句话，左侧聊天里用户输入出现两次；agent 回答流式出现一次后，
下方又多出一条「助手」把同一段内容再显示一次。

**定位（数据库实证）**：`data/opendesign.db` 的会话 `552a00f9-8033-4996-be94-fd6c1d28d422`
共 32 行，每一轮都是成对的重复：

| position | id 形态 | role | run_id | content |
| --- | --- | --- | --- | --- |
| 29 | `552a00f9-8033-…-29-1796243372791` | user | null | 好。做做看 |
| 28 | `dffeb1a1-cb4d-455e-…`（UUID） | user | null | 好。做做看 |
| 30 | `73ec5ac3-803d-…`（UUID） | assistant | run-1796243372791 | （空，客户端占位） |
| 31 | `552a00f9-8033-…-31-1796243754756` | assistant | null | 已交付：`coffee-mini-app.html`… |

UUID 行是前端自己建的（它把 `userMessageId` / `assistantMessageId` 一起 POST 给服务端），
`<conv>-<pos>-<ts>` 行是 `od-server` 的 `insert_message` 自己造的新 id。

**根因**：我们的 `create_run_handler` 只读 `projectId`/`conversationId`/`message`/`currentPrompt`，
**完全忽略** 客户端传来的 `userMessageId` / `assistantMessageId`，于是：

- 建 run 时按新 id 插一条 user 行（应改为 upsert 客户端那条）；
- run 结束再按新 id 插一条 assistant 行（应改为 `UPDATE … WHERE id = assistantMessageId`）。

**上游契约（`apps/daemon/src/routes/runs.ts:2107-2290`）**：

| 情况 | status | code | message |
| --- | --- | --- | --- |
| `userMessageId` 非 string/空/超 128/含非法字符/纯点 | 400 | `BAD_REQUEST` | `userMessageId is invalid` |
| 该 id 已存在但 role ≠ user | 409 | `INVALID_USER_MESSAGE` | `userMessageId must reference a user message` |
| 该 id 属于别的会话 | 409 | `IDEMPOTENCY_CONFLICT` | `userMessageId belongs to a different conversation` |
| `assistantMessageId` 非法 | 400 | `BAD_REQUEST` | `assistantMessageId is invalid` |
| 两个 id 相同 | 400 | `BAD_REQUEST` | `userMessageId and assistantMessageId must be distinct` |
| 有 assistantMessageId 但没有 conversation | 400 | `BAD_REQUEST` | `assistantMessageId requires a conversation` |
| 目标行 role ≠ assistant | 409 | `INVALID_ASSISTANT_MESSAGE` | `assistantMessageId must reference an assistant message` |
| 目标行属于别的会话 | 409 | `IDEMPOTENCY_CONFLICT` | `assistantMessageId belongs to a different conversation` |
| 目标 assistant 行已绑定活跃 run | 409 | `RUN_IN_PROGRESS` | `assistantMessageId is already bound to an active run` |

`isSafeId`（`apps/daemon/src/projects.ts:1600`）：非空、≤128、非纯点、`^[A-Za-z0-9._-]+$`。

上游只在客户端**没给** id 时才 seed 新行（MCP/headless 场景）；给了就 pin，并且
`chat-run-messages.ts:427` 用 `run.assistantMessageId` 做 `UPDATE messages SET …`。

**TodoIDS[]**：TD-9f3c2d18-6b47-4e05-8a92-1d5c3e7b4a60

**实现与验收结果**

- 新增 `od-server::run_pin`：`is_safe_id`、9 张错误表、`claim_user_message`（upsert 不动 position）、`claim_assistant_message`（绑 run_id）、`finalize_assistant_message`（终态只 UPDATE）。
- `create_run_handler` 不再插新行；失败分支把助手行落 `failed` 终态。
- 录制：`runs-bad-user-message-id`、`runs-same-message-ids`（400 两条）；replay 全量 28/37，红项仍是原来那 9 条。
- 集成测试 `run_pins_client_message_rows_instead_of_inserting` 用假 agent 跑完整链路，断言「一轮只 +2 行、id 等于客户端、run_id 已绑定」。
- 真机校验：curl 直发一轮后库里恰好 `u-curl-1` / `a-curl-1` 两行且 `run_status=succeeded`；浏览器无头脚本这一轮没有发出 `POST /api/runs`（另有一个 405：`PATCH /api/projects/:id/conversations/:cid` 未实现），留作下一轮。
- 旧数据：`parity/dedupe-messages.cjs` 按回合结构清理，`data/opendesign.db` 删 20 行，两会话现在严格 user/assistant 交替（18 / 16 行）。
- 真 agent 录制：不做。pin 的效果在数据库不在 HTTP，录不出可复现断言；改用「代码契约 + 集成测试 + 库内实证」，差异已登记 `rust/REPLAY.md`。
- `app_record` 默认会带 trap 用例（本次录出 78 条 `/api/*` 随机路径），已删除并同步 `recorded`；下次录制传 `traps: false`。

**浏览器真机验收（补做）**

无头 Chrome 在项目页发一句，抓包与库内结果：

```
PUT  /api/projects/pin-probe-1/conversations/<c>/messages/5ddb897e…   （user，200）
POST /api/runs                                                         （201）
PUT  /api/projects/pin-probe-1/conversations/<c>/messages/be6c6835…   （assistant 占位，多次 200）
```

库里该轮只有两行：`5ddb897e…`(user) + `be6c6835…`(assistant, `run_id=run-…`, `run_status=succeeded`)，
助手行 id 就是客户端占位 id；DOM 里用户气泡、回答气泡各一条。

**顺带发现（与本轮无关）**：`app-config.agentId` 为 `null` 时前端直接报
「Pick a local agent first (top bar).」，根本不发 `POST /api/runs`——上次「发不出去」就是这个原因，
不是 PATCH 405（那只是 `patchConversation` 静默失败）。对应已知红用例 `app-config`，另立条目跟进。

## TL20261203T190934 — 1 个旧进程 + 2 个真缺功能：宠物与插件市场

**现象（用户 console）**：`/deployments`、`/comments/read`、`/codex-pets/sync` 三条 501；
设置里「内置宠物 → 下载社区宠物」显示同步失败；主页「插件 / 专家套件 / 官方」没有任何信息。

**定位**：

| 现象 | 结论 |
| --- | --- |
| `/deployments`、`/comments/read` 501 | **不是缺功能**，是旧进程。桌面版在跑的 `od-server` 于 04:43 启动，而含这两个端点的构建在 07:06 落地。用当前 `target/release/od-server.exe` 起在 7520 端口实测：两条都回 404（项目不存在时的正确形状），不再 501。**重启应用即消失** |
| `/codex-pets/sync` 501 | 真缺。`GET /api/codex-pets` 我们回 `{pets:[]}`（`local_mode::codex_pets`），`sync` 直接落到兜底 501 |
| 设置里宠物列表为空 | 同上：上游会列「随包发布的 5 个社区宠物 + `~/.codex/pets` 里用户自己孵的」，我们两个根都没扫 |
| 主页插件/专家套件为空 | 真缺。前端首页走 `listPluginsFresh()` → `GET /api/plugins`，我们的实现是**硬编码 `{plugins:[]}`**；上游从 sqlite 的 `installed_plugins` 表读，而这张表由启动时的**bundled 插件扫描器**（`plugins/bundled.ts`）从 `plugins/_official/<tier>/<id>/open-design.json` 灌入 |

**上游资产实测**：`plugins/_official` 共 **479 个插件**、**100 MB**（`examples` 78 MB、`video-templates` 18 MB）；
`assets/community-pets` **5 个宠物**、**7.8 MB**；宠物同步的两个目录是外网
（`petshare` supabase 函数 + `j20.nz/hatchery/api/pets.json`）。

**计划**：宠物先做（小、闭环），插件走 TD-6c0f3a85（大，涉及 100 MB 资产入库策略）：

1. **宠物**：把 5 个社区宠物入 `assets-vendor/community-pets`；实现扫描（随包根 + `~/.codex/pets`，
   同 id 用户副本优先）、`GET /api/codex-pets`、`GET /api/codex-pets/:id/spritesheet`（含 `Origin: null`
   的 ACAO 回显）、`POST /api/codex-pets/sync`（联网写 `~/.codex/pets`，失败回明确 error 而不是 501）。
2. **插件**：`installed_plugins` 表 + 启动扫描器 + `GET /api/plugins`（含 workspace 过滤与
   `isInternalBundledStrategyV2` 排除规则），先录上游形状再实现。
3. 资产入库策略待定：整包 100 MB 入 git / 只入元数据（manifest + 预览，正文按需从上游拷）/ 不入库改为构建期同步。

**TodoIDS**：TD-2f9b6c41-8d37-4a52-9e18-3b7c5d0a9f21（宠物）、TD-6c0f3a85-2b47-4e9a-8d13-5f7a9c2e6b08（插件市场，已存在）

**宠物实现与验收结果**

- 新增 `crates/od-server/src/codex_pets.rs`：`CodexPets`（两个根）、`scan_root`、`sanitize_id`、
  `pick_spritesheet`、`SyncSource`/`SyncResult`、并发下载池；3 个单测（id 清洗、列表优先级与
  `bundled` 标记、manifest 声明路径不得逃出目录）。
- 路由：`GET /api/codex-pets`、`GET /api/codex-pets/:id/spritesheet`、`POST /api/codex-pets/sync`。
- 资产：`assets-vendor/community-pets` 8 个宠物 / 13 MB，mtime 与上游一致（`touch -r`）。
- 录制：`codex-pets-list`、`codex-pets-spritesheet-404`、`codex-pets-spritesheet-ok` 三条，
  回放全绿；全量 **31/40**，红项仍是原来那 9 条。
- 通用修正：`add_etag` 扩展到 `text/plain`；404 文本补 `; charset=utf-8`。
- 测试：`cargo test -p od-server` **196 通过**。
- 环境限制：本机 `petshare` 域名 DNS 失败、`firebasestorage` 连接超时，所以「下载社区宠物」
  在这里必然显示失败（`failed: 34`，逐条错误已回给前端）；换可达网络即可写入 `~/.codex/pets`。
  单请求 8 秒超时避免设置页无限等待。

**仍未动的**：主页「插件 / 专家套件 / 官方」为空，因为 `GET /api/plugins` 还是硬编码 `{plugins:[]}`，
需要 bundled 插件扫描器 + `installed_plugins` 表 + 100 MB 资产入库策略（TD-6c0f3a85）。

**插件域移植结果（M0–M4）**

**资产**：`assets-vendor/plugins/` 三份，共 **100 MB / 1948 文件**：
`_official/`（479 个 manifest，其中 478 个成为已装插件）、`registry/`（官方 419 条 + 社区 5 条种子）、
`plugin-previews/manifest.json`（拆包预览索引）。用 `robocopy /COPY:DAT` 保时间戳，理由同 community-pets。

**新代码**（`crates/od-server/src/plugin/`）：

| 模块 | 对齐对象 | 要点 |
| --- | --- | --- |
| `manifest.rs` | `plugin-runtime/*` + `contracts/plugins/manifest.ts` | zod 的**键序重建**（`specVersion` 前置、未知键追加）、SKILL.md 适配、只填空缺的深合并、`compat` 并集 |
| `record.rs` | `plugins/registry.ts` | 目录 → 记录；字段顺序与 `rowToInstalledPlugin` 一致，空值整键省略 |
| `trust.rs` | `plugins/trust.ts` | `bundled` 与 `restricted` 同档（只给 `prompt:inject`），`trusted` 并入 manifest 要求 |
| `bundled.rs` | `plugins/bundled.ts` | 全树 sha256 内容摘要、摘要不变沿用时间戳、strategy 包排除且不 prune、根缺失不 prune |
| `preview_bakes.rs` | `plugin-preview-bakes.ts` | `manifest.od.bakedPreview` 注入，`od.preview` 不动 |
| `marketplaces.rs` | `{marketplaces,marketplace-seed}.ts` | 种子灌库（官方 manifest 合并 478 条条目并改写 `bundledPreinstallCount`）、zod 键序归一 |
| `installer.rs` | `installer.ts` | 本地目录安装、按 id/manifest name 找随包目录登记、卸载（随包拒改）、升级、改信任 |
| `apply.rs` | `apply.ts` | 必填输入缺失 → 422、`manifestSourceDigest`、pipeline 回退 scenario、已存授权为准 |
| `routes.rs` / `routes_write.rs` | `routes/plugins/{index,assets,marketplaces}.ts` | 9 条读路由 + 11 条写路由 |

**验收数字**：

- `cargo test -p od-server` **213 通过**（新增 17 条插件单测）
- `parity/verify-plugins.cjs`：**478 / 478 条**除绝对路径与时间戳外**逐字节一致**
- `app replay` **40/52**；新增 12 条里 9 条绿，3 条红（`plugins-list`、`plugins-detail`、
  `marketplaces-list`）——原因唯一：录制时把 `source`/`fsPath` 与 `publishedAt`/`addedAt` 归一成 `[..]`，
  回放端**不把 `[..]` 当通配**，所以只要本机路径或首次启动时间不同就必红。语义一致性由上面的
  verify 脚本覆盖（同一份 478 条清单、同一份 manifest 字节）。
- 真机（临时 data 目录）：`/api/plugins` 478 条、`/api/plugins/:id`、`/preview`、`/asset/DESIGN.md`、
  `/api/marketplaces` 全 200；`install`（目录条目）201、`apply` 200、随包 `uninstall` 403。

**登记为差异（`docs/Extensions.md` EXT-003）**：`upload-zip` / 远程 git / 远程 archive 安装本轮
明确不支持（需要 zip 与 git 拉取），返回 422 `unsupported_source`；`apply` 的 `ensure_core_quality_stages`
（核心 plan/critique 阶段补齐）尚未移植，当前按 manifest 原样下发 pipeline。

## TL20261203T214500 — 本地化改动台账 + 列表性能（压缩 / 缓存 / 分批渲染 / 首屏包）

**问题一：本地化改动从来没登记过。** 我们对上游有几处代码级改动（改 `web-vendor/**`、换掉前端壳、
裁剪资产），但没有任何一处写清"改了什么、为什么、上游同步时怎么重放、怎么回退"。
复核结论：`web-vendor/apps/web/src` 957 个文件里 **4 个**与上游不同（3 个是"无工作区身份"的前端兜底，
1 个是 TooltipLayer 的重算封顶），`packages/**` 288 个文件 0 差异，`public/**` 106 个 0 差异。

**问题二：两个内容列表页很重。** `/plugins` 与 `/community` 都只调一次 `GET /api/plugins`，
回全量 478 条（含完整 manifest）= **3.52 MB**，且前后端都没开压缩；首屏还把 478 张卡一次性挂进 DOM。
实测落地页单页传输 **22 MB**，大头是入口 chunk 7.98 MB 与 `percentages` chunk 8.39 MB（静态拉入了
`@excalidraw/excalidraw`）。

**做法**：

1. `parity/diff-vendor.mjs`：把"本地副本 vs 上游"的差异变成可枚举数据（区分 `content` / `eol-only` / `missing-locally`）。
2. `docs/LocalModifications.md`：**LM-xxx 台账**，列固定为「层 / 位置 / 改动 / 为什么 / 上游同步时如何重放 / 回退路径 / 是否需标记 / 关联」；
   首批登记 13 条（含 4 条前端补丁、1 条层替代、3 条行为级、2 条资产、2 条本轮性能）。源码处一律打 `// od-patch: LM-xxx`。
3. `parity/check-local-mods.mjs`：三方一致性自检（台账 ↔ 标记 ↔ 真实差异），挂进提交前清单（AGENTS §4 新增强制规则）。
4. 服务端：`CompressionLayer`（gzip/br）+ 目录类响应 `Cache-Control: must-revalidate` + `If-None-Match` → 304；
   压缩层无条件加的 `Vary: accept-encoding` 在未真正压缩时被抹掉，否则 replay 会当"多出来的头"。
5. 前端：`PluginsView` 60 条/批、`CommunityView` 48 条/批，`IntersectionObserver` 滚到底追加；
   计数与过滤仍用全量数组，动作仍绑单卡。
6. 首屏包：`SketchEditor` 与 `SketchEnginePrewarm` 改 `React.lazy` + `Suspense`，把 excalidraw 挪出静态图。

**结果**：`/api/plugins` 3.52 MB → **980 KB**（gzip）/ 825 KB（br），重复访问 **304**；
落地页单页传输 22 MB → **4.8 MB**；`percentages` 8.39 MB → 1.09 MB，excalidraw 变 6.89 MB 动态 chunk；
首屏卡片 478 → 60/48。`cargo test` **213 通过**、`app replay` **40/52** 不变、`check-local-mods` 通过。

**TodoIDS**：TD-9b3e7a15-4c62-4d81-a0f5-6e28b9d1c743（本地化台账）、TD-5e8f2c94-7a13-4b68-9d02-3f4c7e9a1b58（列表性能）

---

## TL20261204T041144 — 暗色模式（本地化）与配色体系（方案 A）

**议题**：是否要做暗色模式、如何登记为本地化改动、采用什么配色体系。

**结论（知识点）**

1. **上游是主动删掉主题设置，不是没做**。`web-vendor/apps/web/src/state/appearance.ts` 原文：
   “Product removed the theme setting: the workspace surfaces have no dark tokens, so a dark app
   is a broken app. `data-theme` is therefore a constant rather than a preference”。配套堵死有两处：
   `resolveAppTheme()` 把任何持久化的 `dark`/`system` 强制掰回 `light`；`state/config.ts` 还把这个
   被掰回的值**写回磁盘**（`migratedConfig`），把老用户的偏好抹掉。
2. **暗色地基仍然完整**。`styles/tokens.css` 的 `[data-theme="dark"]` 与 `@media (prefers-color-scheme: dark)`
   两块共约 50 个变量仍在；`app-wash.css`、`chat.css`、`home/{entry-layout,home-hero}.css`、`material.css`、
   `viewer/routines.css`、`workspace/artifacts.css`、`ChatRoot.module.css`、`TerminalViewer.module.css`
   已写约 80 处暗色分支；`shiki.ts`、`MentionNode`、`ConnectorLogo`、`SketchEditor`、`TerminalViewer`
   都是「先看 `data-theme`、没有再问 `prefers-color-scheme`」的正确读法。
3. **真正的缺口是字面量色值，且 token 纪律本身不错**：`artifacts.css` 507 行读 `var(--*)`、
   `viewer/core.css` 331、`chat.css` 301、`shell.css` 235。裸色值规模：`styles/**` + `*.module.css`
   共 166 个文件里约 2100 个 `#hex`（98 个文件含），`*.ts/tsx` 约 930 个。风险集中在
   workspace / viewer / home 三带。
4. **已定位 5 个会在暗色下直接坏掉的具体缺陷**：
   ① `applyAppearanceToDocument()` 把用户强调色无条件写进 `--accent`，默认值 `#353535` 落在 `#202020`
   上是黑底黑字（`--accent-contrast` 在暗色又恰是 `#202020`）；
   ② `web-vite/index.html` 的 pre-hydration 脚本硬写 `data-theme='light'`，首帧 FOUC 且与落盘偏好打架；
   ③ `--select-ink: #353535`、`--tick-img`（base64 内写死 `#202020` 底）、6 个 `--tag-*` 在暗色块里
   没有重定义，勾选记号与项目类型标签在深底上不可见；
   ④ `--shadow-*` 是亮色遮罩逻辑，暗色下阴影不产生抬升感，而现状有大量规则靠 shadow 分层；
   ⑤ `meta[name=theme-color]` 写死 `#f7f7f7`，地址栏/系统栏不跟随。
5. **配色体系定为方案 A**：不发明新色板，直接用上游自己那份纯中性灰阶（`#202020` / `#353535` /
   `#494949` / `#5c5c5c`），品牌霓虹绿 `#87ea5c` 与发送键/升级胶囊的 `#00ff08` 对两种底色都过 AA，
   保持主题无关、不换。理由：与上游同源（同步时是「合入」而非「打架」）、零新概念、已有近半 CSS
   在消费它、成本最低。否决方案 B（冷调蓝灰 `zinc/slate`：要连带改 2100 个字面量，等于顺便换品牌气质）
   与方案 C（OLED 纯黑：白色叠层与玻璃材质全失效，留扩展位）。
6. **方案 A 额外只加两条规则**：
   ① **抬升靠底色变浅、不靠阴影**：暗色 surface 阶梯 `#202020 → #262626 → #2e2e2e → #353535`，
   需在 `tokens.css` 暗色块**追加** `--surface-1/2` 两档中间值（现有阶梯从 `#202020` 直接跳到
   `#353535`，浮层与面板同色、边界糊掉），不改任何现有值；
   ② **强调色按对比度派生**：用户色在生效底色上 < 4.5:1 时保持 HSL 的 H/S、只步进 L 到刚好达标，
   `--accent-contrast` 在 `#202020` 与 `#fafafa` 之间取对比更高者。
7. **开关形态定案（三个，都在「设置 → 通用 → 外观」）**：`theme`（`system`/`light`/`dark`，默认 `system`）、
   `accentAutoAdapt`（默认 `true`，关掉则深色强调色原样使用并在面板给出警示）、`useDefaultAccent`
   （默认 `true`，锁 `#353535` 派生、收起色板；关掉才出现 9 色自选）。
8. **产物预览区首版不参与暗色**：`.artifact*` / 预览 iframe / 画布 / 白板外层加 `color-scheme: light`，
   保持亮色真值——产物是「用户自己的设计稿」，暗色化会干扰其对配色的判断。登记为有意偏差，
   后续若要支持，做法是包一层独立 `data-theme` 作用域的 sandbox 容器。
9. **一致性收敛点**：6 处「只在挂载时读一次主题」的实现（`shiki.ts`、`MentionNode`、`ConnectorLogo`、
   `SketchEditor`、`TerminalViewer`、`sketch-colors`）收敛到一个 `runtime/theme-observer.ts` 单例
   （`MutationObserver` on `data-theme` + `matchMedia` change），否则主题一切换就花。
10. **pre-hydration 与挂载后必须同源**：`web-vite/index.html` 的内联脚本与 `appearance.ts` 派生逻辑
    抽成同一个纯函数（`web-vite/src/theme-init.ts` 注入字符串），否则会出现第二次 FOUC（首帧色 ≠ 挂载后色）。
11. **校验脚本 `parity/check-dark.mjs`** 三组断言：① `tokens.css` 的 `[data-theme="dark"]` 与
    `@media (prefers-color-scheme: dark)` 两块**键集合完全相等**（防双写漂移）；② 裸色值清单与
    `docs/Design/DarkMode.md` 的白名单比对（白名单按「文件 + 正则片段」写在脚本里）；
    ③ 两套主题的 WCAG AA 对比度矩阵（正文 4.5:1、边线/大字 3:1）。与 `check-local-mods.mjs`、
    `check-identity.mjs` 并列为提交前必跑。
12. **台账编号策略**：预留 `LM-016` ~ `LM-030` 区间，但**不在代码落地前写成表格行**——
    `check-local-mods.mjs` 的规则 3 要求「需标记 = 是」的条目必须有真实标记，提前登记会让自检报
    「缺标记」。故按 5 批清扫的实际落地顺序逐条登记，每批一次。
13. **工作量**：文档半天 / 基础设施约 1.5 天 / 字面量清扫 3–5 天（主要成本）/ 校验与收尾 1 天。

### 修正（同日复查，第 3 步执行时）

原计划“需要补 4 组暗色 token”，执行时逐条核查使用者，发现 **3 组不该动**：

1. **6 个 `--tag-*` 是零使用者的死 token**。全仓只有 `tokens.css` 在定义，没有任何
   `var(--tag-*)` 引用；暗色重定义零效果。改它得先把它们接上 `.design-card-tag.tag-*`，
   那是另一个改动。
2. **`--tick-img` 不能改 mask**。现图是「`#202020` 盘 + `#00FF08` 勾」，绿勾落在 `#202020`
   底上对比度 **10.83:1**，深色主题下本就清楚（上游注释也写明“深浅两套不用各挑勾色”）；
   而 mask + `currentColor` 会让盘与勾同色，**改变浅色外观**，违反本轮“不改现有值”的前提。
3. **`--selected` 不能翻成近白**。它是「深盘 + 白勾」的**盘底色**（`LibraryPicker` /
   `LibrarySection` 的选中圆，内里是白勾）。翻成 `#ededed` 会让白勾消失；而白勾在
   `#353535` 盘上本身 12.6:1，已经清楚。

实际落地只补三项：`--surface-1: #262626`、`--surface-2: #2e2e2e`、`--select-ink: #ededed`。
同时发现一批**上游已存在的死 `var()`**：`--surface`、`--surface-strong`、`--surface-subtle`、
`--surface-hover` 被引用但从未定义（声明整条失效），已在 `DarkMode.md` §11 登记为后续 TD，
**本轮不动**——给它们补值会突然激活现在失效的声明，等于在“加暗色”名义下改浅色外观。

另一处工具侧修正：`parity/check-local-mods.mjs` 的标记扫描原本只读 `ts/tsx/rs/mjs/cjs/js`，
不读 `.css`。本轮开始 LM 台账会有大量 CSS 补丁，已把 `.css` 加入扫描范围（否则规则 3
会把 CSS 里的真实标记当成“缺标记”）。

**TodoIDS[]**：`TD-3b8d4f21-9c07-4a5e-b612-7f3e0d8c5a94`

**关联**：`docs/Extensions.md` EXT-008（为什么偏离上游）、`docs/LocalModifications.md` LM-016 起、
`docs/Design/DarkMode.md`（配色体系与清扫判据）

### 实施结果

| 项 | 结果 |
| --- | --- |
| 主题状态机 | 三态（`system`/`light`/`dark`），`resolveTheme` 不再钳住；`applyAppearanceToDocument` 写生效值 `data-theme` + `color-scheme` + `meta[theme-color]` + 7 个强调色变量；`App` 订阅系统外观变化（不刷新即跟随） |
| 首帧同源 | `web-vite/index.html` 的内联脚本重写为「三态解析 + 强调色七件套预先算完」；`check-dark.mjs` 抽出来用桩 DOM 跑，与 `accent-contrast.ts` 逐项比对 **142 项全等** |
| 强调色派生 | 按角色拆三个变量：`accent`（填充，永远保真）/ `accentInk`（当文字时保证 4.5:1）/ `accentContrast`（填充上的字取对比更高的一极）。验证：9 色 × 2 主题，`accent` 与用户输入完全一致，`accentInk` 0 组低于 4.5 |
| 设置面板 | 「设置 → 通用 → 外观」：三态分段控件（复用 `seg-control`）+ 两个开关 + 9 色色板 + 四层实时样片；关闭设置回滚到最近已持久化的外观 |
| 运行时一致 | 6 份各自的主题监听收敛为 `theme-observer` 单例（按值去重）+ `useEffectiveTheme`。副作用修正：改强调色不再重高亮整篇 markdown 代码块（`applyAppearance` 每次都写属性，旧实现把「属性被碰过」当「主题变了」） |
| 字面量清扫 | 改为幂等脚本 `parity/dark-sweep.mjs`（属性分类 + 整值精确匹配 + 文件白名单）：**40 文件 / 174 处**；剩余 2263 处进棘轮基线（只许下降） |
| 产物预览 | `color-scheme: light` + 底布针死 `#ffffff`；白板不在此列（工具画布，主题已传给 excalidraw） |
| 新增校验 | `parity/check-dark.mjs`（双块同构 / 棘轮 / 对比度矩阵 / 首帧同源）、`parity/appearance-i18n.mjs`（13 键 × 19 语言 + `Dict`，幂等）、`parity/dark-sweep.mjs`、`parity/dark-baseline.json` |

**验收现状**：`check-dark`（55 变量 / 19 组对比度 / 142 项首帧）/ `check-local-mods`（26 条台账、17 组标记、82 个文件差异）/ `check-identity`（30 项）/ `web-vite` 构建均通过；
**人工验收未做**（需两套主题逐页截图），故 TD 保持【计划中】并标注「代码已完成，待人工验收」，与本仓其它待验收条目同一惯例。

**复查时修正的两个判断**（已写回文档）：
1. 对比度断言不能「一律 4.5:1」——实测上游浅色的语义色药丸本就低于 AA（`--green` 2.97 / `--amber` 2.57），脚本改成「暗色不得差于浅色 + 正文对 ≥ 4.5」；
2. 边框可见性地板取 1.1 而非 3——上游最淡的 `--border-soft` 就是 1.17:1（有意的隐形分隔），地板只用于挡「写成同色」。

---

## TL20261210T171500 — 自定义提供方 + bun 安装的 CLI 检测不到

**议题**：两处可用性缺陷。① 欢迎界面填 API 密钥时只有 7 个固定厂商，自定义能力不够；
② macOS 上用 bun 装的 `pi` / `opencode` 检测不到。

**结论（知识点）**

1. **「7 个厂商」不是厂商清单，是协议清单**。欢迎界面的分段条来自
   `web-vendor/apps/web/src/state/apiProtocols.ts` 的 `API_PROTOCOL_TABS`，恰好 7 项
   （anthropic / openai / azure / google / ollama / senseaudio / aihubmix）。厂商下拉是
   `KNOWN_PROVIDERS.filter(p => p.protocol === apiProtocol)`（`EntryShell.tsx:3050`），
   所以「选哪个厂商」被协议条绑死了：不属于这 7 个协议的服务一律进不来。
2. **现有的「自定义提供方」是一个空选项，不是功能**。`value: ''` 的条目只允许用户手打
   Base URL / Key / 模型；不保存、不复用、不可命名，模型只能临时填。这才是「自定义不够」的实质。
3. **自定义提供方仍然必须落在既有协议上**。daemon 侧 `POST /api/test/connection` 与
   `providers/provider-models.ts` 只认 `ApiProtocol` 的取值；允许「第 8 种协议」等于在
   传输层加一条没人实现的通道。所以自定义条目的模型是：**名称 + 协议 + Base URL + 模型清单
   +（可选）API Key**，挂在 7 个协议之下。
4. **macOS 从 Dock 启动时 PATH 只有系统目录**，已有 `od_env::effective_path()` 兜这一层，
   但兜不住 bun：
   - `login_shell_path()` 用 `/bin/zsh -lc`，登录非交互 shell 只读 `.zprofile` / `.zlogin`；
     而 bun 安装器把 PATH 写进 **`~/.zshrc`**（交互式），所以在 Finder 启动的进程里永远读不到；
   - `extra_dirs()` 在 macOS 只补了 Homebrew 与 `~/.local/bin`，**没有 `~/.bun/bin`**。
   两条都落空，`which("pi")` / `which("opencode")` 必然返回 `None`。
5. **前端的「未检测到」表现是列表整个为空**，不是提示未安装：`EntryShell.tsx:2758` 的
   `candidateCliAgents` 只保留 `available === true` 的项，于是欢迎界面的 agent 条是空的、
   Continue 被 `local_agent_unavailable` 禁用。用户看到的是「什么都没有」，难以定位原因。
6. **只识别到二进制还不够，启动链还要兼容 bun**：`od-agent/runtime.rs` 用 `node` 跑
   `~/.pi/agent/bin/pi-launcher.js`；机器上只有 bun 没有 node 时，检测通过了也会启动失败。
   需要在 `node` 缺失时回落 `bun`，并让 `default_launcher()` 优先用 PATH 上能直接执行的 `pi`。
7. **`which` 有三份实现且不一致**：`od-env::which`（后缀按平台分派）、
   `od-server/src/local_mode.rs` 的私有 `which`（后缀硬编码 `.cmd/.exe/""`）、
   `od-server/src/host_tools.rs::probe`（正斜杠拼接是为逐字节对齐上游 `resolvedPath`）。
   前两份必须合并，第三份保留但写明理由。
8. **选中的 agent 并未真正生效**：`POST /api/runs`（`http.rs:602`）无论 `agentId` 是什么都
   调 `spawn_pi_in`，`agentId` 只用于校验（`http.rs:318`）。这属于既有偏差，本轮**不改**
   （opencode 的事件流解析需要先录真实 `opencode run` 输出做 golden），只在
   `docs/Extensions.md` EXT-009 与 UI 上标注。

**已定决策**

- 自定义提供方**挂在 7 个协议之下**，不新增第 8 个协议；欢迎界面协议条下方给一个
  「添加自定义提供方」入口，与设置页共用同一个管理对话框。
- API Key **按自定义条目各存一份**（`CustomProviderPreset.apiKey`），选中该条目时一次性
  预填 URL / Key / 模型；协议槽位（`apiProtocolConfigs`）仍是运行期唯一真值。

**TodoIDS[]**：`TD-a1c4e7f2-3b95-4d18-8e60-7c2f9a1b4d38`、`TD-b8d2f5a1-6c47-4e93-9a15-2d7b3f8c0e26`

**关联**：`docs/LocalModifications.md` LM-029 ~ LM-031、`docs/Extensions.md` EXT-009。

### 实施结果

| 项 | 结果 |
| --- | --- |
| 自定义厂商数据层 | 新模块 `state/customProviders.ts`：纯函数（合并候选集 / 按 URL 查 / 增删改 / 清单解析 / 脏数据归一）+ `CustomProviderRegistry` 域对象（不可变，每次变更返回新实例）；`AppConfig.customProviders` + 读盘归一化 |
| 候选集统一 | 欢迎界面与设置页的厂商下拉均改为「内置 + 自定义」合并集（自定义优先命中）；`byokFirstPartyBaseUrlHint` 仍只拿内置条目当参照，避免把用户的 host 当作官方厂商 |
| 管理界面 | 新 `CustomProvidersDialog`（名称 / 协议 / Base URL / 可选 Key / 模型清单 / 删除）两处共用；欢迎界面协议条下多一行文字入口 |
| 选中预填 | 选中自定义条目时一次性写入 baseUrl + 默认模型 + 协议槽位；带 Key 的同时预填（欢迎界面与设置页两处都接） |
| i18n | `parity/custom-provider-i18n.mjs`（幂等、`--check`）：18 键 × 19 语言 + `Dict`；zh-CN 中文、其余英文占位 |
| 逻辑自检 | `parity/check-custom-providers.mjs`（无框架、Node 类型剥离直接 import）：14 项——清单解析 / URL 校验 / 必填 / 候选集排序 / 同 id 编辑 / 同 URL 去重 / 删除 / 按 URL 定位与取 Key / 协议隔离 / 脏配置丢弃 / 旧配置归一 / 草稿 / 不可变性 / azure 分支 |
| CLI 检测 | `extra_dirs` 补 bun/npm-global/volta/deno/asdf/mise + `BUN_INSTALL` + `OD_EXTRA_PATH`；登录 shell 改 `zsh -ilc` 优先的多档合并（1.5s 超时 + 标记取样）；`local_mode::which` 委托 `od_env::which`；`node` 缺失回落 `bun` |

**验收现状**：`cargo test --workspace` 全绿（od-env 9 项含 bun 目录 / 超时 / 标记解析 / `OD_EXTRA_PATH`）、`web-vite` 构建通过、
`check-custom-providers`（14 项）、`check-local-mods`（30 台账 / 20 组标记 / 84 文件差异）、`check-dark`、`check-case`、`check-identity`、`check-secrets`、
`custom-provider-i18n --check`、`appearance-i18n --check` 均通过。**人工验收未做**：macOS 上用 bun 安装 pi/opencode 后从 Dock 启动、
以及自定义厂商从新增到重启后的完整回路，需在真机上跑一遍（两类 TD 因此保持【计划中】，标注「代码已完成，待人工验收」）。

