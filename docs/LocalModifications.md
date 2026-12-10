# 本地化改动台账（LocalModifications）

本文件是**我们对上游 OpenDesign 的每一处偏离**的单一真相源。三类东西都在这里登记：

- **代码级补丁**：直接改了 `web-vendor/**`（上游代码的只读副本）里的文件；
- **层替代**：不是改某个文件，而是用我们自己的实现替掉一整层（例如 `web-vite/` 前端壳）；
- **行为级补丁**：代码在内核侧（Rust），但行为与上游不同（另有 `docs/Extensions.md` 记录细节）。

行为级偏离的**完整理由**写在 `docs/Extensions.md`（EXT-xxx），本文件只保留一行摘要并指向它。

## 登记规则（硬规则，见 `AGENTS.md` §4）

1. 任何修改 `web-vendor/**` 的改动，**先**在本文件登记，拿到 `LM-xxx` 编号，**再**改代码。
2. 代码改动点必须有标记：`// od-patch: LM-xxx 一句话说明`（TS/TSX 用 `//`，Rust 同）。
3. 台账条目与标记必须**双向对应**：有条目必有标记，有标记必有条目（"层替代"类除外，见下表 `需标记` 列）。
4. 自检：`node parity/check-local-mods.mjs`。它做三件事：扫标记、扫台账、跑 `parity/diff-vendor.mjs`
   比对 `web-vendor/**` 与上游；三者不一致即非零退出。提交前必跑。
5. `LM-xxx` **永不复用**。删掉一处补丁时，条目保留并标记 `已回退`，写清回退原因。

## 台账

| LM-ID | 层 | 位置 | 改动 | 为什么 | 上游同步时如何重放 | 回退路径 | 需标记 | 关联 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LM-001 | 前端补丁 | `web-vendor/apps/web/src/components/TooltipLayer.tsx` | 给气泡定位写入加"同一 target 每秒最多 40 次"的封顶 | 气泡位置取决于自身 `getBoundingClientRect()`；靠近视口边缘换行时"量→写→再量"来回震荡，无依赖数组的布局副作用把它变成无限更新，React 报 #185（Maximum update depth exceeded）→ **整页白屏** | 该文件改动集中在两处（`positionWritesRef` 声明 + 写入前的 guard），`git diff` 后手工重放；上游若自己加了同样的封顶则整条删除 | 删掉 guard 与 ref 即可回到上游行为（会复现白屏） | 是 | `rust/REPLAY.md` 2026-12-02 第三轮 |
| LM-002 | 前端补丁 | `web-vendor/apps/web/src/components/project-actions/activeFileSharesBeforeDelete.ts` | 无工作区身份时返回 `0`，不再抛错 | 本地单机版没有工作区身份，也就不可能有公开分享链接；上游抛错会连带**拦住删除 HTML 文件** | 单行替换（`throw` → `return 0`） | 改回 `throw` | 是 | `rust/SURFACE.md`（工作区不做） |
| LM-003 | 前端补丁 | `web-vendor/apps/web/src/components/project-actions/useBatchProjectShareCount.ts` | 无身份时分享数按 `0`、`failed=false`、`generation=null` | 上游把"无身份"当失败，导致**批量删除永久不可用**；单机版分享数恒为 0 是事实而非故障 | 三处表达式替换（`resolvedCount` / `failed` / `generation`） | 改回 `current?.count ?? null` 等原表达式 | 是 | 同 LM-002 |
| LM-004 | 前端补丁 | `web-vendor/apps/web/src/components/project-actions/useProjectDeleteFlow.ts` | 无工作区时 `shareReadStatus='ready'`、`activeShareCount=0` | 上游强制 `error` 会让**删除按钮永久禁用、项目永远删不掉**；最终授权仍由 daemon 的 `DELETE` 端点负责 | 两处表达式替换 | 改回 `'error'` 与 `null` | 是 | 同 LM-002 |
| LM-005 | 层替代 | `web-vite/**`（`src/main.tsx`、`vite.config.ts`、`index.html`） | 用 Vite + React 自建入口替掉上游的 Next 壳；别名把 `@open-design/*` 映射到 `web-vendor/packages/*/src` | 上游 `apps/web` 是 Next 应用（SSR + Electron 打包），与"纯 Rust 单进程、静态产物同源托管"的定位冲突；`web/src` 里 `next/*` 引用为 0，所以只需替换入口 | 无需重放：该层是我们的实现，不随上游同步；上游新增页面时只需保证 `web-vendor` 同步并把新组件挂在同一入口 | 不存在（这是架构选择） | 否 | `rust/DECISIONS.md`、`rust/SURFACE.md` |
| LM-006 | 行为级（Rust） | `crates/od-server/src/local_mode.rs` `agents()` | `GET /api/agents` 只报 `pi` 与 `opencode` | 产品定位只支持这两个 agent；上游列 27 个 CLI 及其安装地址，报出来会让用户以为本构建能用它们 | 无需重放（Rust 侧自有实现）；上游新增 agent 字段时同步字段形状即可 | 按上游清单补齐（需同时实现对应 agent 适配） | 是 | `docs/Extensions.md`、`rust/SURFACE.md` |
| LM-007 | 行为级（Rust） | `crates/od-server/src/paths.rs` / `migrate_projects.rs` | 默认项目根用 `~/opendesign` | 上游用 `<data>/.od/projects`；单机版希望用户能在资源管理器里直接看到项目目录 | 无需重放 | 改回 `<data>/projects` | 是 | `rust/REPLAY.md` 2026-12-02 第五轮 |
| LM-008 | 资产裁剪 | `assets-vendor/**`（相对上游 `assets/`） | 只同步文本类资产，跳过预览图/视频等媒体文件 | 媒体体积占绝大多数，而它们只影响观感不影响接口形状；`design-systems` 实测 458 个缺失文件全是媒体，**内容差异 0** | 无需重放：同步脚本 `parity/sync-assets.mjs` 按白名单重跑 | 全量同步（仓库会显著变大） | 否 | `assets-vendor/SYNC.md`、`TD-8e2a5c17` |
| LM-009 | 资产补充 | `assets-vendor/community-pets/**`、`assets-vendor/plugins/**` | 把上游 `assets/community-pets`、`plugins/_official`、`plugins/registry`、`data/plugin-previews/manifest.json` 整包入库 | 我们是独立应用，运行期不能依赖上游 Node 仓库；这些是产品内容（宠物、插件目录、市场种子） | 用 `robocopy /COPY:DAT` 重跑（见 `assets-vendor/SYNC.md`），必须保 mtime | 删除目录并让对应端点回空 | 否 | `assets-vendor/SYNC.md`、`TD-6c0f3a85`、`TD-2f9b6c41` |
| LM-010 | 前端补丁 | `web-vendor/apps/web/src/components/PluginsView.tsx`、`web-vendor/apps/web/src/components/CommunityView.tsx` | 列表改为"先渲染 60/48 条 + 滚动到底自动追加"，计数与过滤仍用全量数组 | 478 张卡一次性挂载导致首屏慢；数据量本身来自契约（上游同样回全量），只能在渲染侧省 | 两处都是"在 `useMemo` 之后加切片 + 哨兵"，`git diff` 后手工重放 | 去掉切片直接用 `visibleCards` / `filteredTemplates` | 是 | 本轮 TD（列表性能） |
| LM-011 | 行为级（Rust） | `crates/od-server/src/http.rs`（压缩与缓存中间件） | 对 text/json 响应启用 gzip/br；`/api/plugins`、`/api/plugins/:id`、`/api/marketplaces` 加 `Cache-Control: private, max-age=0, must-revalidate`，并支持 `If-None-Match` → 304 | 3.5 MB 裸 JSON 每次进页面都要重传；上游无压缩，但这是纯传输层优化，不改响应体 | 无需重放（Rust 侧） | 移除中间件 | 是 | 本轮 TD（列表性能） |
| LM-012 | 前端补丁 | `web-vendor/apps/web/src/components/FileWorkspace.tsx` | `SketchEditor` 与 `SketchEnginePrewarm` 改为 `React.lazy` + `Suspense` | 两者静态 `import '@excalidraw/excalidraw'`，把它整个拉进入口 chunk（实测入口 7.98 MB）；白板是低频功能，不该在首屏就下载 | 两处`import` → `lazy(() => import(...))`，并在两个使用点包 `Suspense` | 改回静态 import | 是 | 本轮 TD（首屏包瘦身） |
| LM-013 | 层替代 | `project.config.toml`、`parity/lib/identity.mjs`、`parity/check-identity.mjs`、`crates/od-server/Cargo.toml`、`parity/{smoke-served,journey,journey-real,bench,replay-guard}.mjs` | 新增「身份单一来源」：产品名 / CLI 名（`odr`）/ MCP 名（`opendesigner`）/ 资源命名空间 / 默认端口与项目根集中在 `project.config.toml`，由校验脚本断言各方一致；服务可执行文件名不再写死在各脚本里 | 我们要与上游同名产品共存，二进制名与 MCP 配置键必须差异化（`od` 会撞 POSIX `/usr/bin/od`，`open-design` 会与官方注册互相覆盖）；而 `Cargo` 读不了外部配置，只能靠校验脚本兜住一致性 | 无需重放：这一层是我们自己的实现，不随上游同步；上游若新增脚本需要起服务，改用 `parity/lib/identity.mjs` 的 `binaryPath()` | 删除四个文件、`Cargo.toml` 的 `[[bin]] name` 改回 `od-server`、五个脚本改回写死路径 | 否 | `docs/Identity.md`、`TD-4b7e1c92-3f58-4a06-9d21-8e5c0a3b7f14` |
| LM-014 | 前端补丁 | `web-vendor/apps/web/src/components/SettingsDialog.tsx`、`web-vendor/apps/web/src/components/use-everywhere/agent-guide.ts` | MCP 服务器键名与 CLI 命令名不再写死（`open-design` / `od`），改为构建期常量 `__OD_MCP_SERVER_NAME__` / `__OD_CLI_NAME__`（由 `web-vite/vite.config.ts` 从 `project.config.toml` 注入）；`agent-guide` 判断「这是 stdio MCP 配置」的旧判据 `"command": "od"` 改为 `"command":` | 硬编码键名会与官方 OpenDesign 的 MCP 注册互相覆盖；硬编码命令名会因改名而静默失效 | 两处都是「字面量 → 常量」的局部替换（`SettingsDialog` 6 处、`agent-guide` 4 处），`git diff` 后手工重放；上游若已抽出同名常量则整条删除 | 字面量改回 `'open-design'` 与反引号 `od`，并删掉常量定义 | 是 | `docs/Identity.md`、`TD-4b7e1c92-3f58-4a06-9d21-8e5c0a3b7f14` |
| LM-015 | 文案重写 | `web-vendor/apps/web/src/i18n/locales/zh-CN.ts`、`web-vendor/apps/web/src/i18n/locales/en.ts` | 各 20 处命令口径重写：反引号 `od` → `odr`、`pnpm tools-dev` → `cargo run -p od-server`、`pnpm --filter @open-design/daemon build` → `cargo build -p od-server`、`apps/daemon/dist/cli.js` → `target/debug/odr` | 上游文案教用户敲一个在我们构建里不存在的命令（`od`）与一套不存在的构建命令（pnpm workspace）；只改 `zh-CN` + `en`，其余 17 个语言保留兜底 | **`node parity/brand-rewrite.mjs`（幂等、可反复跑）**：上游同步后重跑一次即可重放；脚本读 `project.config.toml` 的 `cli.bin`，不写死名字 | `git checkout -- web-vendor/apps/web/src/i18n/locales` | 否（改 40 行文案逐行打标记只会制造噪声；重放方式已完全申明） | `docs/Identity.md`、`TD-4b7e1c92-3f58-4a06-9d21-8e5c0a3b7f14` |

## 暗色模式补丁（LM-016 ~ LM-028，2026-12-04）

本组是「暗色模式」一次落地的全部代码级补丁。完整理由见 `docs/Extensions.md` EXT-008，
配色规范与清扫判据见 `docs/Design/DarkMode.md`。列定义与上方主台账相同。

| LM-ID | 层 | 位置 | 改动 | 为什么 | 上游同步时如何重放 | 回退路径 | 需标记 | 关联 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LM-016 | 前端补丁 | `web-vendor/apps/web/src/state/appearance.ts`、`web-vendor/apps/web/src/App.tsx`、`web-vite/index.html` | 主题从常量恢复为三态：`DEFAULT_THEME='system'`；`resolveTheme` 只做「不合法回落默认」不再钳住；`applyAppearanceToDocument` 写生效值 `data-theme` + `color-scheme` + `meta[theme-color]`，并铺 7 个强调色变量（含新增 `--accent-ink` / `--accent-contrast`）；`App` 的挂载副作用依赖扩到四个字段，另订阅系统外观变化；`index.html` 首帧脚本按三态解析并预先算完强调色七件套 | 上游删了主题设置、把 `data-theme` 降为常量，并把用户存的 `dark`/`system` 写回 `light`；但暗色 token 与近半暗色分支都还在，缺的只是入口 | 改动集中在 3 个函数（`DEFAULT_THEME` 常量 / `resolveTheme` / `applyAppearanceToDocument` 签名与实现）+ `App.tsx` 的两处 effect + `index.html` 一段内联脚本；`git diff` 后逐处替换。`index.html` 属 LM-005 层替代，不单独打标记。上游若自己恢复了暗色则整条删除 | 改回 `FORCED_APP_THEME='light'`、`resolveAppTheme` 钳住、effect 只依赖 `accentColor`、首帧脚本写死 `light` | 是 | EXT-008、`DarkMode.md` §3、TD-3b8d4f21 |
| LM-017 | 前端补丁 | `web-vendor/apps/web/src/state/config.ts`、`web-vendor/apps/web/src/types.ts` | 取消 `theme` 的钳住（`resolveAppTheme` → `resolveTheme`）；删掉「存了 dark/system 就要回写一次」的迁移信号（`migratedConfig` 只看真正的 schema 迁移）；新增 `accentAutoAdapt` / `useDefaultAccent` 的默认值（都是 `true`）与读取归一化；`AppConfig` 加这两个字段 | 不回写才是尊重用户偏好；两个开关要持久化就必须进配置类型，否则设置面板存不住 | 三处表达式 + 两个字段的默认值/归一化；`CONFIG_MIGRATION_VERSION` **不升**（schema 未变，只是语义恢复，升级会误跑老迁移） | 恢复 `theme: resolveAppTheme(parsed.theme)` 与 `migratedConfig = parsed.theme != null && parsed.theme !== FORCED_APP_THEME`，删掉两个新字段 | 是 | EXT-008、`DarkMode.md` §3 |
| LM-018 | 前端补丁 | `web-vendor/apps/web/src/state/accent-contrast.ts`（新文件） | 零依赖纯函数模块：WCAG 相对亮度/对比度、HSL 明度步进（保 H/S 只动 L）、按**角色**派生——`accent`（填充，永远保真）/ `accentInk`（当文字时按 4.5:1 适配）/ `accentContrast`（填充上的字，取对比更高的一极） | 上游把用户色无条件写进 `--accent`，默认 `#353535` 落在 `#202020` 上是 **1.33:1 黑底黑字**；而同一变量同时当填充与文字，任一方向的「修」都会毁掉另一边（霓虹绿当填充可用，当文字只有 1.5:1） | 直接照抄整个文件（**必须保持零 import**：`parity/check-dark.mjs` 用 Node 类型剥离直接 import 它做单测，一旦引入外部依赖就退化成两份实现互相比对） | 删除文件；`appearance.ts` 回到上游的 `accentVars()` 写法 | 是 | EXT-008、`DarkMode.md` §2、§4 |
| LM-019 | 前端补丁 | `web-vendor/apps/web/src/components/AppearanceSection.tsx`（新文件）、`web-vendor/apps/web/src/components/SettingsDialog.tsx`、`web-vendor/apps/web/src/styles/workspace/artifacts.css` | 设置 → 通用新增「外观」块：三态主题（复用既有 `seg-control`，不另造控件）、两个 `toggle-row` 开关、9 色色板（仅关掉默认配色时出现）、四层实时样片；`lastSavedAppearanceRef` 扩为四字段即「关闭设置时回滚到最近已持久化的外观」；新增 `.appearance-*` 样式段（**零字面量**，全部 token） | 上游把 UI 整个删了只留持久化管线，用户没有任何入口 | 新文件可整份照抄；`SettingsDialog` 三处（import / 快照 ref / 通用块插入）；CSS 是追加段，锚在 `.settings-general-block .seg-control` 之后 | 删 `AppearanceSection.tsx`、撤掉 `SettingsDialog` 三处、删除 CSS 段 | 是 | EXT-008、`DarkMode.md` §3 |
| LM-020 | 前端补丁 | `web-vendor/apps/web/src/runtime/theme-observer.ts`（新文件）、`web-vendor/apps/web/src/runtime/use-effective-theme.ts`（新文件）、`web-vendor/apps/web/src/runtime/shiki.ts`、`web-vendor/apps/web/src/runtime/markdown.tsx`、`web-vendor/apps/web/src/components/composer/MentionNode.ts`、`web-vendor/apps/web/src/components/ConnectorLogo.tsx`、`web-vendor/apps/web/src/components/SketchEditor.tsx`、`web-vendor/apps/web/src/components/sketch-colors.ts`、`web-vendor/apps/web/src/components/workspace/TerminalViewer.tsx`、`web-vendor/apps/web/src/components/FileViewer.tsx` | 主题观测收敛为单例（`MutationObserver` on `data-theme` + `matchMedia`，**按值去重**）与一个 React hook；上述 8 个消费点改为订阅 | 补丁前有 6 份各自实现的读主题逻辑，且把「属性被碰过」当「主题变了」——`applyAppearanceToDocument` 每次都写属性，于是**改一次强调色就把整篇 markdown 的代码块重新高亮一遍**；SSR/无属性兜底值还不一致（`ConnectorLogo` 回 `dark`、其它回 `light`） | 两个新文件照抄；8 个消费点都是「删掉本地监听 → 订阅」的局部替换，每处有 `od-patch: LM-020` 注释锚定 | 删两个新文件，各消费点恢复本地 `MutationObserver` + `matchMedia` | 是 | EXT-008、`DarkMode.md` §3、§10 |
| LM-021 | 前端补丁 | `web-vendor/apps/web/src/styles/tokens.css` | 暗色两个块（`[data-theme="dark"]` 与 `@media (prefers-color-scheme: dark)`）**追加** `--surface-1: #262626`、`--surface-2: #2e2e2e`（抬升阶梯）与 `--select-ink: #ededed`；**不改**任何现有值 | 上游暗色块只到 `--surface-3`（`#353535`），且从 `#202020` 直跳 `#353535`，浮层与面板同色、边界糊掉；`--select-ink` 只有浅色值 `#353535`，深底上选中项字色不可见。三处原计划内的改动经复查剔除：`--tag-*` 零使用者、`--tick-img` 的绿勾在深底上 10.83:1 本就清楚且改 mask 会变浅色外观、`--selected` 是「深盘 + 白勾」的盘底色（依据见 `DarkMode.md` §2.2.1） | 三处 `od-patch: LM-021` 注释就地锚定：两处锚在各自块的 `--bg-elevated` 之后、一处锚在 `--select-ink`；上游若自己补了同名变量则删掉对应行（`check-dark.mjs` 的「双块同构」断言会提示） | 删掉两边新增行，回到上游值 | 是 | EXT-008、`DarkMode.md` §2.2 |
| LM-022 | 前端补丁 | `web-vendor/apps/web/src/styles/`（15 个文件）、`web-vendor/apps/web/src/components/`（25 个 `*.module.css`） | 按「属性分类 + 整值精确匹配」把裸色值换成 token：背景类→`--bg`/`--bg-panel`/`--bg-subtle`，文字类→`--text`/`--text-strong`/`--text-muted`/`--text-faint`/`--select-ink`，边框类→`--border`/`--border-soft`/`--border-strong`/`--border-selected` | 166 个文件约 2100 个字面量手改必漏，且上游同步后无法重放；规则表同时就是「怎么重放」 | **`node parity/dark-sweep.mjs --write`（幂等）**：规则表与文件白名单写死在脚本里，上游同步后重跑一次即可；剩余项见下方「未清扫项」 | `git checkout -- web-vendor/apps/web/src/styles web-vendor/apps/web/src/components`（会连带冲掉同目录的其它 LM，需逐个重放） | 否（规则化替换，逐行打标记只会制造噪声；重放方式已完全申明） | EXT-008、`DarkMode.md` §9 |
| LM-027 | 前端补丁 | `web-vendor/apps/web/src/styles/viewer/core.css` | 产物 HTML 预览固定浅色：`.preview-frame-clip` / `.comment-frame-clip` / 预览 iframe 加 `color-scheme: light`，底布针死 `#ffffff`（不跟 `--bg` 翻） | 产物是**用户自己的设计稿**，背景跟着应用主题变会让用户误判自选的底色（选了 `#fafafa` 的卡片在暗色应用里看着是灰的） | 单处：`.viewer-body iframe` 之后追加一段 + 把 `.preview-frame-clip` 的 `background` 从 `var(--bg)` 改成 `#ffffff` | 删掉该段、`background` 改回 `var(--bg)` | 是 | EXT-008、`DarkMode.md` §7 |
| LM-028 | 文案补丁 | `web-vendor/apps/web/src/i18n/types.ts`、`web-vendor/apps/web/src/i18n/locales/`（19 个语言，各 13 键） | 新增外观相关文案键。zh-CN 用中文，其余 18 个语言用英文占位（`t()` 本就 `dict[key] ?? en[key] ?? key`，写显式键只是为了满足强类型 `Dict`） | `Dict` 是强类型接口，19 个字典都标注为它，少一个文件就 TS 报错；手改 19 处必漏，且上游同步会整体覆盖 i18n | **`node parity/appearance-i18n.mjs`（幂等，`--check` 只校验）**：上游同步后重跑一次即可 | 删掉对应键，或 `git checkout -- web-vendor/apps/web/src/i18n`（**注意会同时冲掉 LM-015 的文案改写，需再跑 `node parity/brand-rewrite.mjs`**） | 否（脚本化，理由同 LM-015） | EXT-008、`DarkMode.md` §3 |


## 自定义提供方与 CLI 检测补丁（LM-029 ~ LM-031，2026-12-10）

本组包含两个特性：欢迎界面与设置页的「自定义提供方」管理，以及
macOS/Linux 上 bun 安装的 agent CLI 检测。完整理由见 `docs/Extensions.md` EXT-009。
列定义与上方主台账相同。

| LM-ID | 层 | 位置 | 改动 | 为什么 | 上游同步时如何重放 | 回退路径 | 需标记 | 关联 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LM-029 | 前端补丁 | `web-vendor/apps/web/src/state/customProviders.ts`（新文件：纯函数 + `CustomProviderRegistry` 域对象）、`web-vendor/apps/web/src/components/CustomProvidersDialog.tsx` + `.module.css`（新文件）、`web-vendor/apps/web/src/types.ts`、`web-vendor/apps/web/src/state/config.ts`、`web-vendor/apps/web/src/components/EntryShell.tsx`、`web-vendor/apps/web/src/components/SettingsDialog.tsx`、`web-vendor/apps/web/src/styles/home/entry-layout.css`、`web-vendor/apps/web/src/styles/workspace/artifacts.css`、`web-vendor/apps/web/src/i18n/**`（18 键 × 19 语言 + `Dict`） | 新增「自定义提供方」：`AppConfig.customProviders` 持久化列表（名称 / 协议 / Base URL / 模型清单 / 可选 API Key），厂商下拉把内置 `KNOWN_PROVIDERS` 与自定义条目合并为同一候选集，新增管理对话框（增删改），欢迎界面与设置页共用同一对话框与同一候选集 | 上游的「厂商」被 7 个协议绑死，`KNOWN_PROVIDERS` 是写死的常量数组；不属于这 7 个协议的服务只能用 `value: ''` 的空选项手填，不保存不复用。这是产品需求（本地化网关、自建代理、私有部署），与上游定位无关 | 两个新文件可整份照抄；`EntryShell.tsx` 改动集中在 3 处（候选集来源、选中判定、下拉入口 + 对话框挂载），`SettingsDialog.tsx` 四处（候选集合并、预设列表插入、选中时预填 Key、管理入口 + 对话框）；i18n 用 `node parity/custom-provider-i18n.mjs` 幂等重写；逻辑自检用 `node parity/check-custom-providers.mjs`（14 项）；CSS 锚在 `.protocol-chips--providers` 与 `.onboarding-view__mini-button` 之后 | 删 `state/customProviders.ts` / `components/CustomProvidersDialog.*`，恢复 `KNOWN_PROVIDERS.filter(provider => provider.protocol === apiProtocol)` 原写法与两处新增 CSS/JSX；i18n 键保留无害（无人引用） | 是 | EXT-009、`TD-a1c4e7f2-3b95-4d18-8e60-7c2f9a1b4d38` |
| LM-030 | 行为级（Rust） | `crates/od-env/src/lib.rs`、`crates/od-agent/src/runtime.rs` | PATH 兜底目录补 bun / npm-global / volta / deno / asdf / mise；登录 shell 改多档合并（`zsh -ilc` 优先，1.5s 超时，标记式取样）；新增 `OD_EXTRA_PATH` 显式豁免；agent 启动时 `node` 缺失回落 `bun` | 上游默认「用户的前端是在终端里用 npm 装的」。用户的真实安装方式是 **bun**，其 PATH 只在 `~/.zshrc`（交互）里，登录 shell 读不到；不补这些目录，从 Dock 启动的 app 里可用 CLI 会全部显示为未安装 | 无需重放（Rust 侧自有实现）。上游同位置无对应代码，同步时不会产生冲突；若上游新增了同名能力，以对比测试结果为准取舍 | 删 `extra_dirs` 新增行、`login_shell_paths` 回单档 `-lc`、删除 `OD_EXTRA_PATH` 读取、启动器回落改回只认 `node`（详见 EXT-009 回退节） | 是 | EXT-009、`TD-b8d2f5a1-6c47-4e93-9a15-2d7b3f8c0e26` |
| LM-031 | 行为级（Rust） | `crates/od-server/src/local_mode.rs`、`crates/od-server/src/host_tools.rs` | `local_mode` 的私有 `which()` 删除，改委托 `od_env::which`；`host_tools::probe()` 保留但补注释说明「正斜杠拼接是为逐字节对齐上游 `resolvedPath`，不能共用」 | 同一个「在 PATH 上找命令」的逻辑有三份实现，后缀列表还各不相同（一份按平台、一份硬编码 `.cmd/.exe/""`），mac 上漏目录的问题要改三处 | 无需重放（Rust 侧）；上游同步不影响 | 恢复 `local_mode.rs` 的私有 `which()`（不需要，等价于 LM-030 回退后的行为） | 是 | EXT-009 |

## 差异来源（怎么复核）


```powershell
node parity/diff-vendor.mjs          # 本地副本 vs 上游，清单 + 分类
node parity/check-local-mods.mjs     # 台账 ↔ 标记 ↔ 实际差异，三方一致
```

`diff-vendor.mjs` 会区分三种情况：`content`（实质改动，必须登记）、`eol-only`（只差换行符，
不登记）、`missing-locally`（上游有、我们没同步的文件）。
