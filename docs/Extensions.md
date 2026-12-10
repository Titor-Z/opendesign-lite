# 本项目扩展（上游没有 / 我们加了）

这里只记**有意偏离上游**的东西。每条必须写清：上游怎么做、我们怎么做、为什么、影响面、回退方式。

分两类，别混：

- **行为级偏离**（接口行为、数据形状、能力边界）写在本文件，编号 `EXT-xxx`；
- **代码级本地补丁**（改 `web-vendor/**` 里的文件、替换一层、资产裁剪）写在
  `docs/LocalModifications.md`，编号 `LM-xxx`。两边互相引用，同一件事不在两处重复描述。

规则（见 `AGENTS.md` §4 与 `rust/DECISIONS.md` ADR-014）：
`rust-anything` 的 `app_drift` / `gate` 报出的差异，凡在本文件有登记的，按登记处理；
没登记的差异才当回归看。

---

## EXT-001：`pi` 作为记忆抽取的本地 agent

**状态**：待实现（排期在「记忆」域）

### 上游怎么做

`apps/daemon/src/memory-llm.ts` 的 `pickProvider()` 是三段式：

1. **本地 CLI 优先**：调用方传了 `chatAgentId`（设置页「与聊天一致」）且该 agent 支持
   headless 一次性输出时，直接用这个 agent 跑抽取；
2. **provider 兜底**：`anthropic` / `openai` / `azure` / `google` / `ollama` 直连；
3. **环境凭据**：媒体 provider 配置或环境变量里的 key。

但白名单只覆盖三个 agent：

```ts
// apps/daemon/src/memory-llm.ts
function canUseLocalCliForMemory(agentId, provider) {
  if (agentId === 'claude' && provider === 'anthropic') return true;
  if (agentId === 'codex' && provider === 'openai') return true;
  if (agentId === 'opencode' && provider === 'openai') return true;
  return false;
}
```

注意：`chatProtocolFromAgentId()` **已经**把 `pi` 映射到 `openai` 协议族。所以上游在
「聊天用 Pi」时，记忆抽取会**静默退到 openai provider**——正是设置页那句提示
「支持时会直接使用当前 Local CLI；openai 只作为不支持 CLI 时的备用供应商」。

### 我们怎么做

1. 在 `canUseLocalCliForMemory` 等价的 Rust 实现里加入 `pi`（协议族 = `openai`），
   与 `claude`/`codex`/`opencode` 并列。
2. 在一次性 headless 调用里补 `pi` 分支：非交互 `pi --print`（与本项目 run 管线同一个调用方式），
   stdin 送抽取提示词，stdout 收文本，再走与上游一致的结果解析。
3. 请求带 `chatAgentId: "pi"` 时，`pickProvider` 直接返回本地 CLI provider
   （`baseUrl: "local-cli"`、`credentialSource: "chat-cli"`），不触发任何网络请求。

**默认开启**：用户在设置里选「与聊天一致（Pi）」即生效；provider 只在 Pi 不可用
（未安装、不支持的非交互模式）时兜底。

### 为什么

用户的默认聊天 agent 就是 `pi`。若不加这条，选了「与聊天一致」但实际偷偷调用 openai
（且没有 key 时会直接失败），行为与界面提示不符。

### 影响面

- 只影响记忆抽取（`/api/memory/extract`、`/memory/rules/suggest`、`/memory/connectors/extract`）；
- 不改变聊天主链，不引入网络依赖；
- 抽取调用会启动一次 `pi` 子进程（与上游 claude/codex/opencode 那条路径同性质）。

### 回退方式

1. 删除 allowlist 里的 `pi` 一行 → 行为回到上游（静默退 provider）；
2. 或在设置页把「Memory 模型」改成具体 provider 模型。

### 验收

- `app record` 上游：`POST /api/memory/extract` 传 `chatAgentId="claude"`（有 CLI）的响应形状；
- 我们对 `chatAgentId="pi"` 必须走同一分支，不产生外网请求（可用 `--effects http` 跑一次，要求零出站）；
- 单测：`pickProvider` 在选择 Pi 时返回 `transport: "chat-cli"`、`baseUrl: "local-cli"`。

---

## EXT-002：市场允许联网（上游同样允许，但默认策略不同）

**状态**：待实现（排期在「市场」域）

上游本身允许联网（`POST /api/marketplaces/:id/refresh` 会 fetch 远端 `open-design-marketplace.json`），
差别只在**默认是否主动拉取**：

- 上游：官方目录有本地播种快照（`plugins/registry/`），启动即用，不联网也完整；
- 我们：同样打包快照；用户显式添加的第三方市场才联网；官方目录允许手动刷新。

**为什么**：用户裁定「允许浏览云端市场资源」，同时保留离线可用（无网时仍显示 478 个官方插件）。

**回退方式**：把 refresh 路由改成 501 / 或加 `OD_MARKETPLACE_OFFLINE=1` 环境开关。

---

## EXT-003 插件安装来源：只做本地目录与随包登记

**日期**：2026-12-03

**上游**：`apps/daemon/src/plugins/installer.ts` 支持五种来源——本地目录、zip 上传、
远程 git、远程 archive（`dist.archive`）、`github:` 简写。

**本仓**：只做两种——`source: 'local-folder'`（复制到 `<data>/plugins/<id>`）与目录条目
（`open-design/<id>`，直接以随包目录登记，不联网）。其余来源回 **422 `unsupported_source`**。

**为什么**：zip 需要解压实现、远程 git 需要 `git` 子进程、远程 archive 需要压缩包解析；
这三样都要新依赖，而官方目录里的条目**本机已经随包发布**，走「登记」路径即可，无需下载。

**影响面**：`POST /api/plugins/install`、`POST /api/plugins/upload-zip`。
`POST /api/plugins/upload-folder` 正常（等价于 `local-folder`）。

**回退路径**：用户把插件解压后手工放到任意目录，再用 `upload-folder` 指向该目录——功能等价。

---

## EXT-004 `apply` 不下发核心质量阶段

**日期**：2026-12-03

**上游**：`plugins/apply.ts` 在 `od.pipeline` 缺少 `plan`/`critique` 阶段时会调用
`ensureCoreQualityStages` 补齐（除纯媒体任务），保证五段主链稳定。

**本仓**：`apply` 按 manifest 原样下发 pipeline；没有 `od.pipeline` 时按 `od.taskKind`
回退到随包 scenario 的 pipeline，但**不补齐**缺失阶段。

**为什么**：补齐规则依赖 `od-flow` 的阶段契约，需要与运行链一起验证；本轮先把
「插件能否被应用、输入校验、授权、摘要」做对。

**影响面**：`POST /api/plugins/:id/apply` 返回的 `pipeline.stages` 可能比上游少 `plan`/`critique`。

**回退路径**：在 `plugin/apply.rs::resolve_pipeline` 里补一次阶段拼接，并把 `od-flow` 的阶段
常量作为唯一来源。

---

## EXT-005：MCP 服务端由 Node 进程改为 Rust 原生

**日期**：2026-12-04

**上游**：`apps/daemon/src/mcp.ts`（3216 行）用 `@modelcontextprotocol/sdk` 起 stdio 服务，
工具调用后再向同一个 daemon 的 HTTP 面发请求；工具共 22 个，另有 MCP 观察上报
（`/api/analytics/mcp/context`、`/api/analytics/mcp/event`）与工作区 scope 头。

**本仓**：`crates/od-server/src/mcp/` 手写 JSON-RPC 2.0 over stdio（`protocol.rs`），
工具声明表在 `tools.rs`（**一期 18 个**，二期补 brief 两项，见 EXT-006），执行器
`exec.rs` 只向本地 HTTP 转发。三处有意偏离：

1. **不提供云账号两个工具**（`start_vela_login` / `get_vela_login_status`）：本构建无账号体系，
   列出来只会让 agent 反复尝试调用。差额从 22 变成 20，再由 EXT-006 补齐中；
2. **不发工作区 scope 头**：单机构建没有工作区身份（`rust/SURFACE.md` 第一节），
   上游的 `resolveMcpWorkspaceContext` 没有对应物；
3. **不上报 MCP 观察事件**：本构建不收集用户数据（`/api/analytics/*` 一律 200 空事实）。

**为什么**：技术取舍阶梯要求纯 Rust；SDK 只为了 6 个方法引一整套依赖不划算，
手写传输层约 150 行且便于逐帧比对回包形状。

**影响面**：`tools/list` 少两项云账号工具；`initialize` 的 `instructions` 删掉了
OpenDesign Cloud / Vela 段落（与本构建能力一致）。

**已知欠账**：`write_file`（`POST /api/projects/:id/files`）、`create_artifact`
（`POST /api/projects/:id/artifacts`）、`delete_file`（`DELETE /api/projects/:id/raw/*`）
三条写路径的后端端点在本仓仍是 501/405（上游 72 条项目写路由只落了读面），
所以这三个工具当前会被守护进程拒绘；MCP 层的映射已按上游路径写好，端点落地即生效。
跟 `AGENTS.md` 【计划中】的「`/api/projects` 读/写 35 / 72」同一条欠账。

**回退路径**：若日后接入云端账号，在 `tools.rs` 加回两个定义、在 `exec.rs` 映射到
`/api/integrations/vela/*` 即可；scope 头与观察上报同理。

---

## EXT-006：brief 两个工具（卡片走静态 HTML，不走双向桥）

**日期**：2026-12-04

**上游**：`collect_brief` / `confirm_brief` 依赖 `mcp-brief.ts`（633 行内存草稿状态机、
`briefDraftId` + `nonce` 双内部关联值、15 分钟 TTL）与 `mcp-apps/brief-resource.ts`（521 行
由客户端渲染的 MCP App HTML 卡片，卡片与 agent 通过 postMessage 双向通信）。
决策目录本身在 `packages/contracts/src/api/brief.ts`（8 种产物 × 3 个决策，id/顺序/默认值是协议）。

**本仓**：`crates/od-server/src/mcp/brief.rs` 已实现两个工具与目录本身：

1. **目录逐字对齐**：8 种产物 × 3 个决策、`defaultOptionId` 与上游一致；
   单测 `catalog_is_well_formed` 按上游 `validateOpenDesignBriefCatalog` 的规则自检
   （≤ 5 项、id 唯一、默认值在选项里）；
2. **草稿仓库**：进程内存 + 15 分钟 TTL，`briefDraftId`（UUID）与 `nonce`（随机串）双值，
   `nonce` 不匹配直接拒绘；回复文本里显式提醒模型「内部值不要给用户看」；
3. **`skip:true`** 用每个问题的默认值填满，`complete` 立即为真（对应上游「别问了直接生成」）；
4. **卡片是静态 HTML**（`ui://opendesigner/brief-card.html`）：目录内嵌、无构建、无外部依赖，
   用户的选择通过 `confirm_brief(answers)` 回传，而**不是**卡片 postMessage 直提。

**为什么**：双向桥是厂商相关的 MCP App 协议（`window.openai` / `window.mcpApp` 各不相同），
而「模型拿答案调 `confirm_brief`」这条路在所有客户端都能走通。先保证闭环，再谈卡片体验。

**影响面**：卡片内提交按钮在没有桥的客户端里只把答案打到页面上（需要 agent 转述），
不自动回传；`resources/list` 多一项 `ui://opendesigner/brief-card.html`；工具总数 20。

**回退路径**：无（属于能力补齐）；若日后要接真正的 MCP App 桥，只改 `card_html()` 里的
提交逻辑，工具层不需要动。

**验证**：`node parity/probe-brief.mjs`（collect → confirm → 错 nonce 拒绝，端到端同会话）+ 8 条单元测试。

---

## EXT-007：`install-info` 的语义与 Codex 一键安装

**日期**：2026-12-04

**上游**：`mcp-install-info.ts` 的 `command` 是 **Node 运行时**（`process.execPath`，
打包版是 Electron + `ELECTRON_RUN_AS_NODE=1`），`args[0]` 是 `apps/daemon/dist/cli.js`；
另有 `POST/DELETE /api/mcp/install/codex` 通过 shell 调 `codex mcp add/remove`。

**本仓**：字段集合**逐个对齐**（前端才能原样渲染），但值换成平台真实情况：

1. `command` = 当前可执行文件（`odr.exe`）绝对路径，`args = ["mcp", "--daemon-url", <url>]`；
2. `cliExists` / `nodeExists` 都表示「`command` 这个文件存在吗」（没有 Node 可查）；
3. `webBaseUrl` 恒等于 `daemonUrl`：本构建前端与 API 同源，不存在「不知道 web 端口」的情形；
4. `buildHint` 用本地口径：`cargo build -p od-server`，不出现上游的 pnpm 工作区命令；
5. **不做 Codex 一键安装**：`GET /api/mcp/install/codex/status` 回 `200 {available:false,installed:false}`
   （事实，不是 501），`POST/DELETE` 保持 501。前端 `CodexInstallToggle` 拿到 `available:false`
   就不渲染按钮。

**为什么**：第 5 条若是 501，前端会把它当网络故障并让面板顶部报错（`logs/missing-calls.jsonl`
里该端点已被重试多次）；回「不可用」这一事实才是诚实且不产生噪音的答案。

**影响面**：设置页不再出现「配置到 Codex」按钮；其余 8 个客户端的片段全部可用。

**回退路径**：实现 `codex_cli.rs`（探测 `codex mcp get`、调 `codex mcp add/remove`）后，
把 `mcp_install::codex_status` 改成真实探测即可。

---

## EXT-008：暗色模式（上游刻意不做）

**日期**：2026-12-04

**状态**：实现中（排期见 `AGENTS.md` 的 `TD-3b8d4f21-9c07-4a5e-b612-7f3e0d8c5a94`）

### 上游怎么做

上游**删除了主题设置**，并把 `data-theme` 降为常量。原文（`apps/web/src/state/appearance.ts`）：

> The one appearance OpenDesign ships. Product removed the theme setting: the workspace
> surfaces have no dark tokens, so a dark app is a broken app. `data-theme` is therefore a
> constant rather than a preference — and it must always be PRESENT, not merely non-dark.

配套有三层锁：`resolveAppTheme()` 把持久化的 `dark` / `system` 一律掰回 `light`；
`state/config.ts` 把掰回后的值写回磁盘；`apps/web/app/layout.tsx` 的 `themeInitScript`
在 React 挂载前无条件写 `data-theme="light"`。

但**地基没拆**：`styles/tokens.css` 的 `[data-theme="dark"]` 与
`@media (prefers-color-scheme: dark)` 两块变量完整存在，约 80 处 CSS 暗色分支也保留，
`shiki` / `MentionNode` / `ConnectorLogo` / `SketchEditor` / `TerminalViewer` 仍是
「先看 `data-theme`、没有再问 `prefers-color-scheme`」的正确读法。

### 我们怎么做

1. **恢复三态主题**：`theme: 'system' | 'light' | 'dark'`，默认 `system`；删除强制掰回与
   「把值写回 light」的迁移；`applyAppearanceToDocument` 按生效值同时写 `data-theme`、
   `color-scheme` 与 `meta[name="theme-color"]`。
2. **配色体系沿用上游灰阶（方案 A）**：不改任何现有暗色变量值，只**追加** `--surface-1` / `--surface-2`
   两档中间明度与 `--select-ink`（浅色值 `#353535` 在深底上不可见）。复查时排除了三处计划内的改动：
   6 个 `--tag-*` 是**零使用者**的死 token（暗色重定义无效果）、`--tick-img` 的绿勾在深底上
   10.83:1 本就清楚（改 mask 反而会改变浅色外观）、`--selected` 是「深盘 + 白勾」的盘底色
   （翻成近白会让白勾消失）。详细依据见 `docs/Design/DarkMode.md` §2.2.1。
3. **两条新规则**（写进 `docs/Design/DarkMode.md`）：
   - 暗色下**用底色变浅表达抬升，不用阴影**（`#202020 → #262626 → #2e2e2e → #353535`）；
   - 强调色按对比度派生：不足 4.5:1 时保持 HSL 的 H/S、只步进 L，`--accent-contrast`
     在两极之间取对比更高者。
4. **三个开关**（设置 → 通用 → 外观）：`theme` 三态分段控件、`accentAutoAdapt`（默认开）、
   `useDefaultAccent`（默认开，锁 `#353535` 并收起色板）。
5. **运行时一致性收敛**：新增 `runtime/theme-observer.ts` 单例（`MutationObserver` on `data-theme`
   + `matchMedia` change），上面 5 个运行时消费点 + `sketch-colors` 改为订阅它，避免 6 份
   各自实现的读主题逻辑分叉。
6. **首帧同源**：`web-vite/index.html` 的 pre-hydration 脚本与 `appearance.ts` 共用一个纯函数
   （`web-vite/src/theme-init.ts` 注入），避免「首帧色 ≠ 挂载后色」的二次 FOUC。

### 为什么

本产品定位是设计工具，用户是长时间在深色环境中作业的设计师；夜间/低光场景下白底工作区
是实际的使用阻碍。上游不做是因为「workspace 面无暗色 token，做了就是坏应用」——
这个理由描述的是**未完工状态**，不是「暗色无价值」。地基与近半暗色分支都还在，
补齐 token 与字面量后暗色可行，故以本地化形式补上。

### 影响面

- **只影响前端表现层**：不新增、不修改任何 HTTP 端点，`crates/**` 零改动，
  `app replay` 与 `cargo test -p od-server` 不受影响；
- `theme` 字段的语义从「恒为 light」恢复为「真实偏好」，老用户磁盘上的 `dark` / `system`
  会重新生效（这是期望行为，不是回归）；
- 产物预览区（`.artifact*` / 预览 iframe / 画布 / 白板）**首版不参与暗色**，
  外层显式 `color-scheme: light`，保证用户设计稿的配色判断不受干扰；
- 主题切换会让代码块按新主题重绘（`shiki` 的 `cache` 已按 `d`/`l` 分键），
  缓存条目数上限不变。

### 回退方式

1. 把 `state/appearance.ts` 的 `DEFAULT_THEME` 改回 `'light'`、恢复 `resolveAppTheme` 的钳住行为；
2. 删除设置面板的「外观」块（配置字段可留在 `AppConfig` 里当作无效数据）；
3. `git checkout -- web-vendor/apps/web/src/styles/tokens.css` 撤销追加的暗色变量。

三步都不涉及 Rust 与数据，回退无迁移成本。

### 验收

- `node parity/check-dark.mjs`：双块键集合相等、裸色值在白名单内、AA 对比度矩阵全绿；
- `node parity/check-local-mods.mjs`：台账 ↔ 标记 ↔ 实际差异三方一致；
- 人工：9 个主要页面在两套主题下无浅色残留、无黑底黑字；系统切深色**不刷新即跟随**；
  刷新无 FOUC；`accentAutoAdapt` 关掉后选 `#353535` 会变黑底黑字（预期，证明开关真接线）。

### 与上游同步时的重放清单

| 上游变动 | 重放动作 |
| --- | --- |
| `state/appearance.ts` 改版 | 本仓改动集中在 3 个函数：`DEFAULT_THEME` 常量、`resolveAppTheme` 实现、`applyAppearanceToDocument` 签名（新增 `theme`/`accentAutoAdapt`/`useDefaultAccent`）。`git diff` 后逐个替换；若上游自己恢复了暗色，整条删除 |
| `state/config.ts` 改版 | 删掉两处：`theme: resolveAppTheme(...)` 的钳住、`migratedConfig` 里的 theme 分支；新增 3 个字段的默认值与归一化 |
| `styles/tokens.css` 改版 | 追加块（`--surface-1/2`、`--select-ink`、`--selected*`、`--tag-*`、`--tick-img`）按 `[data-theme="dark"]` 单块结尾锚定插入；`check-dark.mjs` 的键集合断言会提示漏插 |
| 上游新增 `--*` 变量 | 在两块同时补（脚本会报「双块不同构」），暗色值取上游在该变量上的 `color-mix` 语义手动推算 |
| 字面量清扫过的文件 | 见 `docs/LocalModifications.md` 对应 LM 条目的「如何重放」列；每批都记录了替换模式（`#fff` → `color-mix(in srgb, var(--text-strong) X%, transparent)` 等），可直接照模式重扫 |

---

## EXT-009：agent CLI 检测扩展（bun / 多包管理器 + 手动路径）与 `agentId` 未生效的事实

**日期**：2026-12-10

**状态**：实现中（排期见 `AGENTS.md` 的 `TD-b8d2f5a1-6c47-4e93-9a15-2d7b3f8c0e26`）

### 上游怎么做

上游 `GET /api/agents` 列 27 个 CLI，`available` 由 daemon 侧的探测决定（同样依赖 PATH），
并且每个 agent 定义里有 `installUrl` / `docsUrl`，设置页能引导用户去装。上游没有
「附加 PATH 目录」或「手动指定 CLI 路径」这类设置，用户只能自己去修 shell 配置。

### 我们怎么做

1. **补全包管理器目录**：`od_env::extra_dirs()` 三平台追加 `~/.bun/bin`、`~/.npm-global/bin`、
   `~/.volta/bin`、`~/.deno/bin`、`~/.asdf/shims`、`~/.local/share/mise/shims`，
   并在 `BUN_INSTALL` 存在时追加 `$BUN_INSTALL/bin`；Windows 追加 `%USERPROFILE%\.bun\bin`、
   `%LOCALAPPDATA%\pnpm`。
2. **登录 shell 多档解析**：macOS 依次尝试 `zsh -ilc`（交互+登录，能读到 `.zshrc`）/ `zsh -lc` /
   `bash -lc`，Linux 依次 `sh -lc` / `bash -lc`；**合并**而非首个命中，并对 `-i` 加 1.5s 超时
   保护（交互式 shell 可能停在提示符上挂死守护进程）。
3. **手动兜底靠显式环境变量，不动接口**：`OD_EXTRA_PATH`（`;` 分隔的目录列表）追加到路径候选清单，
   `OD_PI_LAUNCHER` / `OD_NODE_BIN` 分别覆盖启动脚本与 JS 运行时。这样探测与启动走同一条 PATH，
   不靠界面输入也能修好；也避开了为两个客户端输框新增查询参数的接口膨胀。
4. **启动链兼容**：`od-agent/runtime.rs` 在找不到 `node` 时回落 `bun`；`default_launcher()`
   优先用 PATH 上的 `pi`（可直执行的 shim），再回落到 `pi-launcher.js`。
5. **`agentId` 未生效的事实必须写明**：`POST /api/runs` 目前恒走 `pi`（`spawn_pi_in`），
   选 `opencode` 只是选择本身生效、运行仍由 pi 承接。UI 会给 opencode 标「实验」。

### 为什么

用户的实际安装方式是 **bun**，不是 node/npm。设计工具的用户不该被要求去改 `.zshrc`
才能让应用看见自己已经装好的 CLI。前两条是「自动识别」，第三条是「用户永远能自己修」，
两条路都留着才算真修好。

### 影响面

- `crates/od-env`（PATH 与 `which`）、`crates/od-agent`（启动器回落）、`crates/od-server`
  （`local_mode::which` 改为委托）；
- 不新增任何 HTTP 端点或查询参数：`app replay` 不受影响；
- 前端零改动（本轮不动设置页；需要时用环境变量修）。

### 回退方式

1. `od_env::extra_dirs()` 删掉新增目录行；
2. `login_shell_paths()` 恢复单档 `-lc`；
3. 删除 `OD_EXTRA_PATH` 的读取；
4. 启动器回落（`node` → `bun`）改回只认 `node`。

### 验收

- `cargo test --workspace` 全绿，含新增 `od-env` 单测（`~/.bun/bin` 在候选目录内、
  `-ilc` 超时能回落、`which` 能从 bun 目录命中、`OD_EXTRA_PATH` 生效）；
- macOS 实测（bun 安装）从 **Finder / Dock** 启动：`GET /api/agents` 两项 `available: true`
  且 `path` 指向 `~/.bun/bin/...`；设置页「测试」有版本号回包；
- 手动兑底生效：设 `OD_EXTRA_PATH` 指向任意目录后，里面的 CLI 能被探测到。

### 未做的部分（下一轮）

设置页的「手动指定 CLI 路径」输入框没做：它要同时进入探测与 `POST /api/runs` 的启动链，
而启动链目前恒走 `pi`（见上）。先做 UI 只会给出一个看起来能改、实际不影响运行的开关。

---

## 待登记的候选

以下几项已有意偏离，但还没写成条目（按优先级）：

| 候选 | 简述 | 关联 |
| --- | --- | --- |
| `kind`/`mime`/`artifactManifest` 暂不切 | 沿用本仓取值，影响 `/files`、`/raw`、`/versions` | `rust/REPLAY.md` 技术债 |
| `TooltipLayer` 重算封顶 | 挡住 React #185 白屏 | `rust/REPLAY.md` 2026-12-02 第三轮 |
| `CrashBoundary` | 手写入口缺 Next/Electron 兜底 | 同上 |
| 默认项目根 `~/opendesign` | 上游 `<data>/.od/projects` | 同上，第五轮 |
