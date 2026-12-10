# AGENTS.md

本文件是项目的主控文档：进度看板、认知修正、开发规范、备注。讨论记录在
`docs/Taolun.md`，发布记录在 `docs/Release.md`。

## 开发流程（固定四步）

1. 每次开发前，先把本轮讨论按格式写入 `docs/Taolun.md`，取得新的 `TaolunID`。
2. 把本轮计划的待办写入下方【计划中】，`TaolunID` 指向第 1 步的记录。
3. 任务完成后，把条目从【计划中】移入【已完成】。
4. 经验证与测试、发版前，把条目从【已完成】移入【已发布】，同时更新
   `CHANGELOG` 与 `docs/Release.md`。

## 1 进度看板

列固定为：`TodoID | TodoName | TodoContent | TaolunID`。
`TodoContent` 写明"做什么 + 验收条件"。

### 计划中

| TodoID | TodoName | TodoContent | TaolunID |
| --- | --- | --- | --- |
| TD-d18c1c2e-7a91-4f52-9a44-6d2ee0a9c8c1 | 深链 404 修复 | `od-shell::static_site::resolve` 对 SPA 一级路由前缀（`/projects/**` 等）即使带 `.html` 也回退 `index.html`，其余缺失资源仍 404；深链 URL 加载后 iframe 渲染出页面即验收 | TL20261203T031421 |
| TD-1f5f8f6c-6f0c-4a5c-9f4b-6a2a3d8a6a01 | workspace-scope 形状修复 | `GET /api/projects/:id/workspace-scope` 按契约返回可辨识联合 `{kind:'unbound',projectId,workspaceId:null,context:null}`；深链预览骨架屏消失且发出 `/raw/index.html` 即验收 | TL20261203T031421 |
| TD-6f2b0d54-3c1a-4e7b-9a10-2c5f0e7b1a44 | SPA 回退按上游重对齐 + 路由清单补漏 | `static_site` 改按 `static-spa.ts` 的 `Accept`/前缀规则，静态响应头与 404 形状对齐；`extract-routes.mjs` 补收正则注册与方法循环；`app replay` 6/6 通过且清单 434 条即验收 | TL20261203T035612 |
| TD-44c1f0a7-58b2-4d29-8a3e-7b1c9d2e5f60 | 单元：applyUrlPreviewBridgesToHtml | `/raw` 按 `odPreviewBridge`/`odMotionPreview` 注入桥脚本，注入后 HTML 与上游逐字节一致（用 `/raw?...` app case 逐字节回放 + Rust 单测）；截图/选择/评论锚点的桥才可用 | TL20261203T035612 |
| TD-9a3c7e12-6b48-4f01-9d55-3e0b8c7a2d19 | 单元：injectCommentBridge | 皮球/画笔注入与上游 `apps/web/src/runtime/comment-bridge.ts` 输出逐字节一致；picker 点击回 `od:comment-target` 即验收 | TL20261203T035612 |
| TD-2b8e5c41-9d37-4a6f-8c02-1f7b6e3a4c58 | 评论与历史版本端点 | `comments/read`、`conversations/:cid/comments` 全组、`comment-sync-state`（无工作区→`null`）、`files/*splat/versions*` 逐个 `app record` → 实现 → `app replay`；前端意见列表/发送/版本面板实测通过即验收 | TL20261203T035612 |
| TD-5c0d9e73-2a14-4b8c-9f60-8d3e1a7b2c95 | 打开/编辑器与导出（图片+HTML） | `GET /api/editors`、`POST open-in`、`dialog/open-folder`、`POST export/image`、`POST export/html`、`GET export/manifest` record→实现→replay；打开预览后控制台无 501 即验收 | TL20261203T035612 |
| TD-b2c4f7a8-3e91-4d05-b673-8a1c9e2f5d06 | `app-config` 默认 agent | 上游 `GET /api/app-config` 在未选 agent 时回一个可用默认值（前端拿到 `agentId=null` 会直接报「Pick a local agent first」、根本不发 `POST /api/runs`）；先 `app record` 看上游真实值与顺序，再让 `app-config` 用例转绿即验收 | TL20261203T065842 |
| TD-9b3e7a15-4c62-4d81-a0f5-6e28b9d1c743 | 本地化改动台账 | 建 docs/LocalModifications.md（LM-xxx 台账：层/位置/改动/为什么/重放/回退/关联），源码打 // od-patch: LM-xxx，自检脚本 parity/check-local-mods.mjs 校验「台账 ↔ 标记 ↔ 真实差异」三方一致并接入 AGENTS §4 强制规则。ode parity/check-local-mods.mjs 通过即验收 | TL20261203T214500 |
| TD-5f7c2a93-18d4-4b6e-a07f-3c9e2b5d8142 | TSX 内联色暗色化（遗留） | `*.tsx` 里界面语义色的 53 处内联色改为 `currentColor` 或 CSS 变量：`FileTypeIcon`(19)、`LibraryAssetMeta`(10)、`ProjectRunStatusIcon`(7)、`EditorIcon`(5)、`Icon`(3)、`collab/FileSyncBadge`(3)、`SiriOrb`(2)、`sketch-model`(2)、`AgentIcon`(1)、`MatrixLoader`(1)；品牌 logo / 宠物 / 海报整文件不动（名单见 `docs/Design/DarkMode.md` §9.3）。验收：两套主题下逐个目视图标仍可辨 + `check-dark.mjs` 棘轮不变 | TL20261204T041144 |
| TD-8b3e5d17-6c02-4f49-b158-2a7d9c4e6031 | 剩余裸色值清扫（阴影 / rgba 叠层 / 语义色族） | 2263 处棘轮内剩余量继续下降：`box-shadow` 序列改「底色阶梓 + 描边」；`rgba(255,255,255,x)` 逐个判断意图（高光进白名单、叠层改 color-mix）；单色 `#2da44e` / `#2563eb` 类归到 `--green`/`--blue`/`--red`/`--amber` 四族。验收：`dark-baseline.json` 总数下降且两套主题目视无回归 | TL20261204T041144 |
| TD-5e8f2c94-7a13-4b68-9d02-3f4c7e9a1b58 | 列表性能：压缩+缓存+分批渲染+首屏包 | /api/plugins 传输 3.52 MB → gzip 980 KB、重复访问 304；/plugins//community 首批 60/48 张、滚到底追加；@excalidraw 移出静态入口（入口 7.98→7.61 MB，percentages 8.39→1.09 MB，excalidraw 变 6.89 MB 动态 chunk）；落地页首屏传输 22→4.8 MB。数字记 ust/PERF.md 即验收 | TL20261203T214500 |
| TD-a7b3e91c-5f28-4d6a-8c04-2e9b1f7d3a05 | `PATCH`/`DELETE` 会话 | `PATCH /api/projects/:id/conversations/:cid`（改名、sessionMode）与 `DELETE` 同路径现回 405；前端 `patchConversation` 静默失败，发送前的会话状态写不进去。按上游 `routes/project/conversations.ts` 先 `app record` 再实现，两条用例 replay 绿即验收 | TL20261203T065842 |
| TD-3f7e9c21-5b84-4d3a-9e17-6c2b8a4d5f03 | 工作区/协作的本地等价物 | 无成员/无云同步；`/api/workspaces`、`/api/project-locations`（含 scan 认领）、项目归属与共享状态的本地版；`workspace-scope` 读面已通。项目目录可绑定/解绑且前端目录树跟着变即验收 | TL20261203T053308 |
| TD-4a8d1e63-97c2-4b5f-8d30-1e6f5b9c7a24 | 媒体本地管线 | `/api/media/config`、`/api/media/tasks`、本地缩略图/转码（ffmpeg 可选）；云端 AI provider 后置。上传一张图片能生成缩略图且任务能轮询到完成即验收 | TL20261203T053308 |
| TD-5b9e2f74-1a63-4c8d-9f21-3a7c6d0e8b45 | 记忆库（含 pi 抽取扩展） | 本地 Markdown 存储 + 索引/检索 + `/events` SSE；抽取分层：本地 CLI 优先 → provider 兜底；`pi` 接入（`docs/Extensions.md` EXT-001）。选「与聊天一致（Pi）」时抽取走 pi 且零外网请求即验收 | TL20261203T053308 |
| TD-7d1f4b96-3c85-4e0f-b241-5c9e8a2d6f37 | 技术债：`kind`/`mime`/`artifactManifest` | 切到上游 `code`/`text`/`binary` 分桶与完整 MIME 表，补 `.artifact.json` 侧车 + 推断链与 `mtime` 小数精度；影响 `/files`、`/raw`、`/versions`。三端点在 `app replay` 上逐字节一致即验收 | TL20261203T053308 |
| TD-8e2a5c17-4d96-4f1a-c352-6d0b9e3a7f58 | 技术债：资产枚举与取值对齐 | `design-templates` 嵌套条目（13 条 `parent:variant`）、`design-systems` swatches 取值、`prompt-templates`/`skills` 过滤；四条红用例变绿即验收 | TL20261203T053308 |
| TD-65362cab-d42a-402a-923c-a44ceb5877b6 | M0 性能基线量化 | 在老笔记本上测冷启动秒数、空项目常驻内存、打开已有项目秒数三项数字，与上游 `556ccc524a` 一并记录；三项数字齐全即验收 | TL20261201T224500 |
| TD-7bd5d9b2-dac1-4c29-969d-14aa937345de | TD-ENV 上游运行环境准备（已降级） | 仅在需要跑上游 e2e 回归时执行：用 corepack 或 mise 启用 pnpm 10.33.2 与 Node 24，或工作副本中用 bun 1.4.4 补 `workspaces`；上游仓库保持只读 | TL20261202T020257 |
| TD-384a1b3c-c46a-460f-a027-78e5f4cc378a | od-shell 壳与前端 | 能力层：Tauri 2 包 WebView 加载 Vite 静态产物；前端 React 代码不改；构建期才用 Node；冷启动 < 2s 即验收。窗口尺寸对齐上游 Electron：默认 `1280×900`，最小 `900×600`（`apps/desktop/src/main/runtime.ts` 主窗口；再小分隔布局会重叠） | TL20261202T020257 |
| TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3 | od-core 与 od-assets | 能力层：提示词渲染、skill 选择、craft 注入、设计系统匹配，资产编译期嵌入；与上游逐字节一致即验收 | TL20261202T020257 |
| TD-991e3823-a9c2-421d-bc7e-854c637797d6 | od-flow 调度与控制 | 能力层：`od-next/` 与 `task-store`（约 6.4k 行）的状态迁移、marker 结算、续跑、冷启动；状态序列逐字段一致含逆境即验收 | TL20261202T020257 |
| TD-c6af8165-4f0a-4458-8f31-63336c5bdc96 | od-verify 验收 | 能力层：写盘证据、交付有效性、截断与未完成判定、提问即否决、结算事实；同一模型输出得同一结论即验收 | TL20261202T020257 |
| TD-85349048-f741-4c77-8842-43b37af0902a | od-jury 评审 | 能力层：Design Jury 状态机、协议解析、打分与持久化；用上游 5 个 canonical fixture 回放，同轮次同分数同终态即验收 | TL20261202T020257 |
| TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0 | od-server 后端 | 能力层：axum + rusqlite 承接 daemon HTTP/SSE；与 Node daemon 同请求双跑，一致率 100% 后切换 | TL20261202T020257 |
| TD-8e27ad34-84e0-4bed-afc6-f64923ca3918 | 前端重计算 wasm 化 | 大 diff、缩略图批处理等重计算走 wasm；包体与常驻内存对比达标即验收 | TL20261202T020257 |
| TD-6c1a94f3-2d70-4b85-a3e9-9f47d1c6b802 | 设置页「连接到编程助手」可用 | **代码已完成，待人工验收**：补 `GET /api/active`（`active-get` replay 1/1）；实现 `GET /api/mcp/install-info`（字段集合与上游一致，EXT-007）与 `install/codex/status`（回不可用事实，replay 1/1）；实现 stdio MCP 服务端（`initialize`/`tools/list`/`tools/call`/`resources/list`/`resources/read`），18 个工具 + `od://` 资源；`cargo test -p od-server` 245 通过；stdio 探针实测 `list_projects`、`get_active_context`、`resources/list` 正常。待人工：`/settings` 面板截图 + Claude Code 真装一轮 | TL20261204T143000 |

| TD-3b8d4f21-9c07-4a5e-b612-7f3e0d8c5a94 | 暗色模式（方案 A：沿用上游灰阶） | **代码已完成，待人工验收**：三态主题（跟随系统/亮/暗）+ 两个独立开关（`accentAutoAdapt`、`useDefaultAccent`），落在「设置 → 通用 → 外观」；补齐 `tokens.css` 暗色缺口（`--surface-1/2`、`--select-ink`，复查后剔除了 `--tag-*`/`--tick-img`/`--selected*` 三组无用或有害改动）；修 5 处已定位缺陷（强调色黑底黑字→按角色派生 `accent`/`accentInk`/`accentContrast`、pre-hydration 硬写 light、缺失 token、阴影不抬升→新增 `--surface-1/2` 阶梓、`theme-color` 不跟随）；字面量清扫改为幂等脚本 `dark-sweep.mjs`（40 文件 174 处）+ 棘轮基线；新增 `parity/check-dark.mjs`（双块同构 / 棘轮 / 对比度矩阵 / 首帧同源 142 项）与 `appearance-i18n.mjs`。已绿：`check-dark` / `check-local-mods`（26 条台账 / 17 组标记 / 82 个文件差异）/ `check-identity` 30 项 / `web-vite` 构建。待人工：9 个页面两套主题截图 + 系统切深色不刷新即跟随 + 刷新无 FOUC | TL20261204T041144 |
| TD-b47e1d92-6c35-4a80-9f1e-2d5a8c3b7e60 | 跨平台运行时补齐（PATH / 数据目录 / 资源根） | **代码已完成，待人工验收**： GUI 进程 PATH 极简导致 macOS/Linux 认不出 `pi`/`node`/编辑器，资产路径 12 处依赖 CWD，数据目录只有 `%APPDATA%`-无对应。新增 `paths::effective_path()`（macOS `/bin/zsh -lc`、Linux `/bin/sh -lc`）并给子进程注入；新增 `paths::default_data_dir()` 三平台分派；新增 `paths::asset_root()`（`OD_ASSET_ROOT` → 向上找 `project.config.toml` → CWD）并替换全部写死的 `assets-vendor/...`；`missing-calls.jsonl` 改 `data_dir/logs`。验收：`cargo test --workspace` 全绿，Windows 上设 `OD_ASSET_ROOT` 指向资源目录后插件/技能/设计系统仍可列 | TL20261210T042529 |
| TD-3c9d5b71-8a4e-4f02-b6d3-7e1c9a25f084 | 三平台桌面打包（Tauri 2 + GitHub Actions） | **代码已完成，待人工验收**： `od-server::daemon` 抽取（`DaemonConfig`/`serve() -> DaemonHandle`）；新建 `crates/od-desktop`（`setup()` 起守护进程 → 拿到真实端口 → 代码建窗口，`1280×900`/最小 `900×600`，single-instance，关窗先 shutdown）；`bundle.resources` 挂 `assets-vendor/**`、`web-vite/dist/**`、`assets-manifest.json`；身份由 `parity/sync-tauri-identity.mjs` 从 `project.config.toml` 生成并纳入 `check-identity`；`parity/build-assets-manifest.mjs` + `parity/check-case.mjs`；CI 矩阵 Win(NNIS/currentUser)/macOS(dmg universal, ad-hoc)/Linux(AppImage+deb)，tag 直发正式版。**Windows 安装包已实测**（100.3 MiB / 安装 238 MB / 478 插件 / 首帧占位页即时 / 卸载清理干净）；三平台 CI 待 push 后跑。验收：三平台安装包可安装并从开始菜单/Dock/应用菜单启动出图、`/api/plugins` 478 卡、发消息拿到回复 | TL20261210T042529 |
| TD-d1a84f37-5b92-4e6c-8a70-6f3e2c9b1d84 | 公开仓库合规与卫生 | **代码已完成，待人工验收**： 根 `LICENSE`（Apache-2.0）+ `NOTICE`（标注派生自上游、`web-vendor`/`assets-vendor` 来源与改动指针）；根 `README.md`（定位/下载/构建/文档索引/许可）；`git rm --cached tmp-ds tmp-rg tmp-replay-guard` + `.gitignore` 补 `/tmp-*`；`parity/check-secrets.mjs` 接入 CI。验收：`gh repo create --public` 后 `node parity/check-secrets.mjs` 通过、`git ls-files tmp-*` 为空、README/LICENSE/NOTICE 齐备 | TL20261210T042529 |

### 已完成

| TodoID | TodoName | TodoContent | TaolunID |
| --- | --- | --- | --- |
| TD-8e3b25a7-4c19-4f60-b8d2-7a39c5e1f074 | MCP brief 子系统 | 移植 `mcp-brief.ts` 内存草稿状态机（`briefDraftId` + `nonce`、15 分钟 TTL）与 8 种产物 × 3 个决策的目录（与 `packages/contracts/src/api/brief.ts` 逐字对齐）；落地 `collect_brief` / `confirm_brief`（含 `_meta` 取 locale、`skip` 用默认值、错 nonce/未知选项拒绝、内部值不外泄）与静态卡片资源 `ui://opendesigner/brief-card.html`。验收：`cargo test -p od-server` 254 通过（含 brief 8 条）、`node parity/probe-brief.mjs` 同会话 collect→confirm→错 nonce 拒绝全部符合预期 | TL20261204T143000 |
| TD-4b7e1c92-3f58-4a06-9d21-8e5c0a3b7f14 | 身份单一来源与改名落地 | 建仓库根 `project.config.toml`（产品名/`odr`/`opendesigner`/端口/默认项目根）+ `docs/Identity.md`；`crates/od-server/build.rs` 生成 `OUT_DIR/identity.rs`；前端 `__OD_MCP_SERVER_NAME__` 常量与 `zh-CN`+`en` 文案重写脚本 `parity/brand-rewrite.mjs`；`[[bin]]` 改 `odr`、`odr mcp`、无参 `odr` 起服务并开浏览器。验收：`node parity/check-identity.mjs` 23 项通过、`check-local-mods` 通过、`target/debug/odr.exe` 可运行、`web-vite` 构建通过 | TL20261204T143000 |
| TD-ca4611e6-5155-4986-922c-cbd1f6470622 | 基于项目创建设计系统端点 | `POST /api/projects/:id/design-system-copy` 返回 200，创建 `user:<slug>` 设计系统、新项目与会话，复制源文件、写 `context/source-context.md` 与 `pendingPrompt`，并让 `GET /api/design-systems` 列出该用户条目；源项目缺失 404、已是设计系统 400 `PROJECT_ALREADY_DESIGN_SYSTEM`，失败整体回滚。点击按钮不再 501、新项目文件与设计系统列表可见即验收 | TL20261204T020917 |
| TD-6c0f3a85-2b74-4d9e-a130-4b8d7e1f9c56 | 市场（离线目录 + 联网刷新） | `plugins/_official`（100 MB / 478 个已装插件）与 `plugins/registry` 入 `assets-vendor/plugins`；启动扫描 + `installed_plugins`/`plugin_marketplaces`；首页 478 张卡、`/api/plugins/:id`+预览+资产、官方目录离线可列，`POST /api/marketplaces`/`:id/refresh`/`:id/trust` 允许 https 联网。`parity/verify-plugins.cjs` 478/478 逐字节一致即验收 | TL20261203T190934 |
| TD-2f9b6c41-8d37-4a52-9e18-3b7c5d0a9f21 | 内置宠物与社区同步 | 8 个社区宠入 `assets-vendor/community-pets`（13 MB，mtime 对齐）；扫描随包根 + `~/.codex/pets`（同 id 用户副本优先）；`GET /api/codex-pets`、`:id/spritesheet`、`POST /api/codex-pets/sync`（联网写 `~/.codex/pets`，逐条 error 封顶 10）。设置里能看到 8 个宠物、可达网络下能落盘即验收 | TL20261203T190934 |
| TD-9f3c2d18-6b47-4e05-8a92-1d5c3e7b4a60 | run 与消息行绑定（pinning） | `POST /api/runs` 读 `userMessageId`/`assistantMessageId`，按上游 9 张错误表校验；合法则 upsert 这两行并绑定 `run_id`，终态 `UPDATE … WHERE id = assistantMessageId`；不再插新行。一轮之后该会话只 +2 行、输入与回答各渲染一次即验收 | TL20261203T065842 |
| — | — | — | — |
| TD-6a1d2f84-9c53-4b17-a8e0-3f5c7b92d4e1 | deployments 列表端点 | `GET /api/projects/:id/deployments` 读本地 `deployments` 表、剥掉 `providerMetadata`、项目缺失 404；实测 200 `{"deployments":[]}`，replay 2/2 | TL20261203T045621 |
| TD-7c3e5a90-1d64-4f28-b7a2-9e0c4d8b6f15 | comments/read 端点 | 补 `project_comment_read_state`、`project_comment_seen` 两张表；`GET/PUT /comments/read` 两种形状与校验顺序按上游；replay 5/5 | TL20261203T045621 |
| TD-8d4b6f27-3a95-4c1e-9b73-2f0a5c8e1d46 | files versions 读端点 | `GET .../files/*/versions` 读 `.file-versions/<sha256 前 24 位>/manifest.json`，含 `?bootstrap=0`、基线版本合成、三档错误形状与 Buffer 序列化；replay 4/4，真实项目面板列出「Version 1」 | TL20261203T045621 |

### 已发布

| TodoID | TodoName | TodoContent | TaolunID |
| --- | --- | --- | --- |
| TD-c0a29991-b799-4eb9-970a-363d931e9da3 | TD-DOC 文档体系落地 | 建 `AGENTS.md`、`docs/Taolun.md`、`docs/Release.md`、`CHANGELOG`，并回填已有讨论与路线 | TL20261202T010000 |
| TD-a99ebb2b-5bf2-4cbe-8480-de73c3b64b3b | TD-GIT 版本库初始化 | 本地 `git init`，`AGENTS.md` 与 `docs/` 全量入库，首次提交完成 | TL20261202T015000 |
| TD-a1c4e7f2-3b95-4d18-8e60-7c2f9a1b4d38 | 自定义提供方（名称 / URL / Key / 模型） | 随 0.2.1 发布：`AppConfig.customProviders` 持久化（名称 + 协议 + Base URL + 模型清单 + 可选 Key）；域对象 `CustomProviderRegistry`（不可变值对象）+ 纯函数算法；厂商候选集改为「内置 + 自定义」合并（两处下拉共用）；新增 `CustomProvidersDialog` 增删改，欢迎界面与设置页共用；选中自定义条目一次性预填 URL/Key/模型；`parity/check-custom-providers.mjs` 14 项点 + `custom-provider-i18n.mjs`（18 键 × 19 语言）均绿且已接入 CI。**人工未验**：新增条目 → 测试/获取模型 → 重启仍在 → 可编辑删除 | TL20261210T171500 |
| TD-b8d2f5a1-6c47-4e93-9a15-2d7b3f8c0e26 | bun 安装的 agent CLI 在 mac 上检测不到 | 随 0.2.1 发布：`od_env::extra_dirs` 补 `~/.bun/bin` 等包管理器目录 + `BUN_INSTALL` + `OD_EXTRA_PATH` 逃生口；`login_shell_paths` 改多档合并（`zsh -ilc` 优先 + 1.5s 超时 + 标记式取样）；`local_mode::which` 委托 `od_env::which`；`node` 缺失回落 `bun`。已绿：`cargo test --workspace`（含 od-env 9 项新增单测）。**人工未验**：bun 安装 pi/opencode 后从 Finder/Dock 启动，`/api/agents` 两项 `available: true`、`path` 指向 `~/.bun/bin/*` | TL20261210T171500 |

## 2 讨论记录

位置：`docs/Taolun.md`。每条记录含一个 `TaolunID`，并携带 `TodoIDS[]` 与本轮计划互相追溯。
讨论未记录不得开工。

## 3 认知修正

列固定为：`技术方向 | 版本号 | 认知纠正 | TaolunID`。陈述句、知识点式、去情绪词。

| 技术方向 | 版本号 | 认知纠正 | TaolunID |
| --- | --- | --- | --- |
| TypeScript / OpenDesign 提示词 | 0.27.3 | 用 `assemble-prompt --head 1` 只比对首行，无法发现属性名、版本号、指令正文的漂移；核对提示词必须整段逐字节 diff。 | TL20261201T214000 |
| TypeScript / OpenDesign 提示词 | 0.27.3 | 手抄上游常量会产生静默漂移：`strategy_version` 被抄成 task profile 的版本号，comment-identity 指令整段为旧文案，`<od-next-step>`、`<od-artifact-focus>` 两个标签名在上游并不存在。真值必须由上游代码生成。 | TL20261201T214000 |
| TypeScript / OpenDesign 生产轮 | 0.27.3 | 生产轮不是裸文本，而是 `<open_design_request_turn schema="open-design.od-next-request-turn/v1">` 信封，payload 为固定续跑指令 + 每轮 host protocol；继续靠同一个 native session 承载上下文，不把计划正文拼回消息。 | TL20261201T214000 |
| TypeScript / OpenDesign 主链 | 0.27.3 | OD Next 主链用 `FORBIDDEN_POST_BUILD_SEMANTICS` 显式禁止后置评审，stage 契约固定为 discovery、plan、generate 三段；"自动审查"属于独立的 Design Jury 子系统，两者不耦合。 | TL20261201T220000 |
| Electron / Next.js | Electron 41.3.0、Next.js（`apps/web`） | 打包版走 `OD_WEB_OUTPUT_MODE=server`，即独立的 Next SSR sidecar 进程；非打包版本身支持静态导出 `apps/web/out`。启动慢的主因是 Electron + Next 服务 + Node daemon 三进程叠加，与核心逻辑无关。 | TL20261201T221500 |
| Node / rust-anything | — | rust-anything 是**本项目对齐验收的强制手段**（见开发规范「对齐与验收」）：拆解用 analyze，实现前 record，实现后 replay，单元 bridge→record→diff→gate。工具定位已从"可用可不用的辅助"改为"每一步的验收与审查"。 | TL20261202T083000 |
| 工程流程 | — | 只保留一份进度真相源：进度以根 `AGENTS.md` 为准，`rust/MAP.md` 与 `rust/DECISIONS.md` 降级为工具产物与决策档案。 | TL20261202T010000 |
| Rust / 版本历史 | `.file-versions`（上游 `project-file-versions.ts`） | 历史存在**项目目录内**的 `.file-versions/<sha256(fileName) 前 24 位>/manifest.json`（`schemaVersion: 2`），不是数据库表；而且 `GET /versions` 带写副作用（历史为空时合成 `Version 1` 基线）。把它当“纯读接口”设计会既读不到上游已写的历史，又让版本面板永远空白。 | TL20261203T045621 |
| 工程流程 | `rust-anything app record` 5.1.0 | `app record` 会用本次输入重写 `recorded` 列表并删除未列入的旧用例文件（包括未跟踪的新用例）。新用例必须与旧 `--inputs` 合并到同一次调用里录，不能分两次跑。 | TL20261203T045621 |
| Rust / workspace-scope | 契约 `ProjectWorkspaceScope` | 该端点的 `scope` 是**可辨识联合**（`kind` 判别），未绑定项目必须回 `{kind:'unbound',projectId,workspaceId:null,context:null}`；回字符串 `"unbound"` 会让前端 `validScopeForProject` 校验失败、`projectResourceAuthority` 停在 `pending`，文件预览永久停在骨架屏且不发 `/raw/`。 | TL20261203T031421 |
| SPA 静态回退 | `od-shell::static_site` | 回退判据按上游 `static-spa.ts`：方法 + 排除四个前缀 + `Accept` 含 `text/html` 或 `*/*`；**与文件名扩展名无关**。缺失的 chunk（`Accept: */*`）也会拿到 `index.html`，所以我之前“H-04：缺资源必须 404”的断言是错的。 | TL20261203T035612 |
| Rust / 平台 cfg | rustc 1.100 | 把「只在一个平台成立」的函数用 #[cfg(target_os=...)] 整个包起来，等于让其它平台的编译期检查消失：Windows 上 cargo test 全绿，Linux CI 一编译就报 5 处 E0515（&[...] 返回临时值引用）。做法：**逻辑代码在所有平台都编译，只把「数据差异」交给 cfg 或无副作用的 cfg! 分支**；另可 ustup target add x86_64-unknown-linux-gnu 后跑 cargo check --target 自查。 | TL20261210T171500 |
| Rust 字符串偏移 | 上游 TS（UTF-16 下标） | JS 的字符串下标是 UTF-16 码元，Rust 是 UTF-8 字节偏移。上游 `findQuestionFormCloseTag` 返回下标；直接对拷会得到错位值（`İ` 占两个字节），必须在类型上区分并按字节切片。 | TL20261202T023000 |
| Rust `regex` 缺少 lookaround | regex 1.x | 上游用零宽前瞻表达「标签名后必须紧跟空白、`/` 或 `>`」（`critiqueGrammarTagPattern`、`od-card` 开标签）。Rust `regex` 不支 lookaround，需改写为等价形式：`(?:[\s/][^>]*)?>` 或匹配后手工校验边界字符。 | TL20261202T024000 |
| Node 对照环境缺 `zod` | 上游 `packages/contracts` | `contracts/critique.ts` 顶层 `import { z } from 'zod'`，未装依赖时整个文件无法导入。**已解决**：`parity/` 内 `pnpm add zod@3.25.76`（与上游 `packages/contracts/package.json` 同一版本），只用于生成 golden，不进发布物；`parity/node_modules/` 已入 `.gitignore`。 | TL20261202T024000 |
| 副本目录层级 | 上游 `apps/web` | `src/index.css` 用 `../../../packages/components/src/styles.css` 这种跨包相对导入。副本必须保留 `apps/web` 这一层（`web-vendor/apps/web/src`），压成 `web-vendor/web/src` 会让相对路径指到仓库外，构建报 ENOENT。 | TL20261202T100000 |
| pnpm 12 拦截构建脚本 | pnpm 12.25.1 | `ERR_PNPM_IGNORED_BUILDS` 会让 `pnpm install` 直接失败（esbuild 的 postinstall 被拦）；`package.json` 的 `pnpm.onlyBuiltDependencies` 已不再被读取。前端依赖改用 **npm** 安装。 | TL20261202T100000 |
| 副本内裸导入解析 | Node 模块解析 | `web-vendor/**` 里的文件向上找不到 `node_modules`。做法：`web-vendor/node_modules` 建目录联接（junction）指向 `web-vite/node_modules`，一次解决，不必逐包安装。 | TL20261202T100000 |
| tower-http 压缩 | 0.6 | 压缩层即使**没真压缩**也会给响应加 `Vary: accept-encoding`；上游（express 无压缩）不发这个头，`app replay` 会把它当「多出来的头」直接判红。加了压缩就必须在未压缩时抹掉该 token，已压缩时保留。 | TL20261203T214500 |
| zod 对象重建 | `@open-design/contracts` | `z.object().parse()` 会按 **schema 定义顺序**重建对象，未知键追加末尾；所以 `installed_plugins.manifest_json` 以 `specVersion` 开头而非原文 `$schema`。重排必须发生在**合并之前**（先解析 sidecar 再深合并 adapter），否则 adapter 补的键会插到中间，与上游字节不一致。 | TL20261203T214500 |
| Vite 别名要一条通配 | 上游 import 形态 | 上游大量 `@open-design/contracts/analytics` 这类子路径导入；逐个包写别名会连续失败（contracts → release → platform）。用 `^@open-design/([a-z][a-z0-9-]*)(/.*)?$` 一条正则映射到 `web-vendor/packages/$1/src$2`。 | TL20261202T100000 |
| Node.js | v24.23.0 与 v22.23.4 并存 | 本机存在两份 Node 运行时：pnpm 自带的 `AppData/Local/pnpm/bin/node.exe` 与 pi 自带的 `AppData/Local/pi-node/current/node.exe`。同一 shell 内不同时机可能解析到不同版本，
真值生成与回放脚本必须在开头打印 `process.version` 并写入记录。 | TL20261202T022000 |
| pnpm / Node engines | 本地 pnpm 12.25.1，上游 pin 10.33.2 | 上游 `engines` 要求 pnpm `>=10.33.2 <11`，本地 12.x 超出上界。应通过 corepack 或 mise 使用仓库固定版本，不以全局版本执行 install。 | TL20261202T022000 |
| 包管理器可替换性 | bun 1.4.4、pnpm 10.33.2 | 上游锁定的 pnpm 版本不是硬约束，安装器可替换。但上游将 `packages`、`overrides`、`onlyBuiltDependencies` 写在 `pnpm-workspace.yaml`，bun 需要在 `package.json` 声明 `workspaces` 才能链接子包；该修改只能在拷贝出的工作副本中进行，上游仓库保持只读。行为真值由代码与资产生成，与安装器无关。 | TL20261202T015517 |

| 主题系统 / 暗色模式 | 上游 `state/appearance.ts` | 上游移除主题设置的理由「workspace surfaces have no dark tokens, so a dark app is a broken app」描述的是**未完工状态**而非不可行：暗色 token 与近半暗色分支都还在，缺的只是几个变量与大量字面量。补齐后暗色可行，代价是字面量清扫。 | TL20261204T041144 |
| 强调色 | `state/appearance.ts` / `accent-contrast.ts` | 一个颜色变量同时承担「填充」与「文字」两种角色时，任何按对比度做的单向适配都会毁掉另一边：霓虹绿当填充完全可用、当文字在浅底只有 1.5:1；而若为凑对比度把填充压暗，会得到暗橄榄 `#358711`，等于改掉用户刚选的颜色。必须按角色拆成 `accent`（保真）/ `accentInk`（适配）/ `accentContrast`（极点选取）。 | TL20261204T041144 |
| CSS 死 `var()` | `styles/tokens.css` | 未定义的自定义属性不会报错，只会让整条声明静默失效。本仓 `--surface` / `--surface-strong` / `--surface-subtle` / `--surface-hover` 一直是「引用了但没定义」，6 个 `--tag-*` 则是「定义了但没人用」。给前者补值会突然激活失效声明（等于悄悄改浅色外观），二者都要单独当技术债处理，不能揉进暗色改造。 | TL20261204T041144 |

超过 20 条时拆到 `docs/Pitfalls.md`，本文件保留指针。

## 3.1 范围边界

不做的接口与能力见 `rust/SURFACE.md`：它回答「哪条 501 该补、哪条该放着」。
新增或删除 501 路由前先查这张表；不做的域不做空数组占位。

## 4 开发规范

### 工具定位（先读这一节，再读下一节）

1. **rust-anything MCP 只负责「拆分任务 + 单步验收证据」**：`analyze` 拆单元、`app_record` 录上游真值、
   `app_replay`/`record`/`diff`/`gate` 给出该步是否对齐。它是标尺，不是需求来源。
2. **做什么、不做什么、做到什么程度，由人与本文件 / `rust/SURFACE.md` 决定**：
   工具的目录规范、审批流程、`1:1` 之类的默认目标，都不能反过来变成产品需求。
3. **工具的判词不是产品结论**：`app_drift` 报的 `port regression`、`gate` 的红项、
   `map` 里的“未移植”，只能说明「与上游不同」；它是否可接受，要看本文件、
   `rust/SURFACE.md` 与 `docs/Extensions.md` 里的记载。有意偏差必须登记，不得默默对齐。

### 对齐与验收（硬规则，优先级最高）

本项目是 OpenDesign 的**纯 Rust 移植**：功能接口与实现必须与上游高度一致，
每一步的验收与审查**必须使用 rust-anything MCP 的工具**。具体强制项：

1. **拆解用 `analyze`**：先 `rust-anything analyze <上游仓库>` 生成单元清单（484 单元），按波次推进；不许凭感觉切文件。清单入库为 `rust/ANALYZE-UPSTREAM.md`。
2. **新端点先 `app record`**：实现任何服务端端点之前，先用 `rust-anything app record` 从**上游原 daemon** 录下真实行为（含错误形状、校验顺序、响应字段），再实现。不许从前端调用反推形状就动手。
3. **实现后必须 `app replay`**：每一处改动跑 `rust-anything app replay`，通过或给出登记理由（写入 `rust/REPLAY.md` 的未登记差异表），不许"先用着再说"。自写旅程脚本**不能替代** replay——它只覆盖开发者想到的路径。
4. **单元 `bridge` → `record` → `diff`**：纯函数单元按工具契约建 crate，完成判据是 `diff` 全绿 + `gate` 通过；已有手工 golden 的要逐步迁移。
5. **行为差异不掩盖**：凡是"看起来能用但实际不一致"（响应字段名、校验顺序、轮询语义、隐形契约如子进程 cwd），一律先录后改、先对后上。
6. **SSE 等流式**：`app record` 录不到流的，用"抓上游原始字节存 fixture 再逐帧比对"的等价手段对齐，同样要留记录。

历史教训（多轮验证）：跳过上述流程造成的 bug——`content-type` 缺 charset、`etag` 缺失、`runId` 形状（`run.id` vs 顶层 `runId`）、404 校验顺序、workspace-scope 轮询 501 导致页面周期性空白、agent 用服务进程 cwd 启动导致回答错位——全部是"读代码 + 自写测试"发现不了、replay 一轮就抓出来的。

### 本地化改动登记（硬规则，与上面同等优先级）

我们是独立应用，允许对上游做本地化改动（改 `web-vendor/**`、换掉一层、偏离某项行为），
但**必须先登记、再动手**，且必须能回答「改了什么、为什么、怎么回退」：

1. 任何修改 `web-vendor/**` 或有意偏离上游行为的改动，**先**在 `docs/LocalModifications.md`
   登记 `LM-xxx` 条目（改了什么 / 为什么 / 上游同步时如何重放 / 回退路径 / 关联 TD-EXT），**再**改代码。
2. 代码改动点必须带标记：`// od-patch: LM-xxx 一句话说明`。"层替代"类（如 `web-vite/` 壳）
   不逐行打标记，在台账里注明即可。
3. 提交前必须跑 `node parity/check-local-mods.mjs`：它比对台账、源码标记与
   `node parity/diff-vendor.mjs` 的真实差异，三者不一致即失败。
   另需跑 `node parity/check-case.mjs`（大小写敏感审计，Linux 唯一的失败面）与
   `node parity/check-secrets.mjs`（凭据扫描，公开仓库的硬闸）；打了安装包或改了资产时
   还要跑 `node parity/build-assets-manifest.mjs` 与 `--check`，保证清单与磁盘一致。
   **动过颜色/主题的提交还要跑 `node parity/check-dark.mjs`**（双块同构 / 字面量棘轮 /
   对比度矩阵 / 首帧同源），以及 `node parity/appearance-i18n.mjs --check`（若碰过 i18n）。
   配色规范与判定流程见 `docs/Design/DarkMode.md`；`parity/dark-baseline.json` 里的裸色值
   数量**只许下降，不许上升**。改了自定义提供方（`state/customProviders.ts`）还要跑
   `node parity/check-custom-providers.mjs`（候选集合并 / 去重 / 脏数据归一），
   以及 `node parity/custom-provider-i18n.mjs --check`（若碰过 i18n）。
4. 行为级偏离的完整理由写 `docs/Extensions.md`（`EXT-xxx`），台账只留一行摘要并互链。
5. 一条 `LM-xxx` 永不复用；删掉补丁时条目保留并标 `已回退`，写清原因。

- 尽量使用 OOP 面向对象的模式来设计模块、拆分模块，同时融入编程界的设计模式来做架构
- 如果有需要使用 MVC 的地方，则优先使用 MVC，如果不涉及 MVC，则使用第 1 条的方式
- 如果使用 TypeScript 语言，则使用 TS 的 class 来做面向对象
- 如果使用 JS，请优先考虑使用 TS；如不建议，则使用 ESNext 语法 + Class 实现 OOP 设计
- 如果可以使用 switch，就不要使用多余的 if else
- 如果可以使用三元运算，就不要使用 if else
- 遇到 if true 这样的场景，优先使用 if (else) 来做流程分断
- 循环语句不应嵌套多层，最多 2 层，超出则拆分成函数压缩层级
- 命名要有实际意义，不要定义多余无用的变量和常量
- 每个类、变量、函数要加入中文注释
- 决不允许使用中文来命名函数、变量等关键字（红线）
- 能作为公共函数、公共类、公共方法的能力应单独抽离，便于其他模块复用与后续打包成工具包
- 写代码要具备架构师思维，站在全局角度设计模块与衔接
- 写文档要站在产品经理的角度，用普通人都能听懂的文案
- 做 UI 要站在 UI 设计师的角度考虑审美、交互、配色
- 生成的代码要有良好的人类可阅读性，复杂繁琐则推倒重来
- TS 项目应根据情况编写 `.d.ts`，写清每个字段含义、每个模块职责、每个流程控制的原因
- 发布 npm 包时忽略 test 等与源码、readme 无关的文件
- `AGENTS.md` 与 `docs/` 全部纳入版本库；对外发布时不得包含密钥、令牌等凭据
- 上传 GitHub 优先使用本地 `gh` 命令行工具；通过 GitHub 发布到 NPM 时，在 Github Tokens 中配置 NPM Token
- 避免不必要的辅助标签与说明，让布局本身发挥解释作用

### Rust 语境映射

Rust 无 class：用 `struct + impl + trait` 表达 OOP，trait 承担接口与多态，组合优先于继承。
`switch` 对应 `match`；"能用三元就不用 if else" 在 Rust 中是 `if/else` 表达式。
"公共能力独立模块" 对应拆成独立 crate 或独立 `mod`，对外只暴露稳定接口。
中文注释、禁止中文标识符、命名有意义、循环不超过 2 层，原样适用。
TS 相关条款仅约束保留下来的 React 前端与 `.d.ts` 文件。

### 技术取舍阶梯（硬规则）

1. 一级：**纯 Rust**（默认选项）
2. 二级：**Rust 核心 + wasm**（浏览器侧必须运行的重计算）
3. 三级：**Rust 核心 + 极薄 JS 适配**（仅限无法避免的 DOM/事件桥）
4. 级外：**Node/Bun 只允许出现在构建期**，发布物不得包含 `node` 或 `node_modules`
5. 禁止：Node 常驻进程、Electron、Next SSR、napi 绑定
6. 上游把依赖标为 `unknown` 时，按上述阶梯依次尝试，不得直接回退到 Node

## 5 发布记录

位置：`docs/Release.md`，版本号倒序，每条含 `TodoLists[]` 聚合。`CHANGELOG` 只保留最新版本。

## 6 备注

- `TaolunID`：时间戳格式唯一 ID，例如 `TL20261201T224500`，`TL` 为讨论前缀。
- `TodoID`：`TD` + UUID，例如 `TD-xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`（实际值见进度看板）。
- 本文件与 `docs/` 均在版本库内，不写凭据。
