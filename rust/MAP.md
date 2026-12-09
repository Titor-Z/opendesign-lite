# MAP — OpenDesign → Rust

> 进度真相源为根 `AGENTS.md`。本文件是能力层边界与单元索引，不承担进度登记职责。
> 决定档案见 `DECISIONS.md`，验收矩阵见 `ACCEPTANCE.md`。

## 目标

用纯 Rust 重写 OpenDesign（`D:/open-design`，0.27.3，commit `556ccc524a`）的核心：
提示词与规范资产、调度与控制、验收、评审。行为与上游一比一，外壳换 Tauri，
运行时不含 Node/Bun。外围（界面、打包、市场、媒体、多语言）按 `AGENTS.md` 的取舍阶梯处理。

## 能力层（主表）

依赖方向单向：`od-shell → od-server → od-flow → od-verify / od-jury → od-core → od-assets`。

| Crate | 关注点 | 上游对应 | 体量 | 状态 |
| --- | --- | --- | --- | --- |
| `od-assets` | 设计系统、atom、场景、craft 规范 | `design-systems/` 154 套、`plugins/_official/atoms` 13、`plugins/_official/scenarios` 15、`craft/` 13 条 | 资产 | open |
| `od-core` | 提示词渲染、skill 选择、craft 注入、设计系统匹配 | `packages/contracts/src/prompts/`（可移植子集）、`apps/daemon/src/craft.ts` | 约 4.2 万行中的可移植子集 + 106 行 | open（探针 A 进行中） |
| `od-flow` | 调度与控制：状态迁移、marker 结算、续跑、冷启动 | `apps/daemon/src/strategies/od-next/`（24 文件 4627 行）、`strategies/task-store.ts`（1759 行） | 约 6.4k 行 | open |
| `od-verify` | 验收：写盘证据、交付有效性、截断与未完成、提问即否决 | `run-write-evidence.ts` 66、`question-form-detect.ts` 24、runtimes 层 `deliverableValid` 约 300～500 行 | 约 0.4k 行 | open |
| `od-jury` | 评审：Design Jury 状态机、协议解析、打分、持久化 | `apps/daemon/src/critique/`（18 文件 3482 行）+ 5 个 canonical fixture | 约 3.5k 行 | open |
| `od-server` | 后端：HTTP/SSE、sqlite、路由 | daemon 的 HTTP 面（非全量 `server.ts`） | 待测绘 | open |
| `od-shell` | 壳与前端：Tauri 2、WebView、前端静态产物 | 替代 `apps/desktop`（Electron）与 `apps/web/sidecar`（Next SSR） | 新增 | open |

## 已验证的等价点

| 项 | 证据 |
| --- | --- |
| plan 轮 bundle | `assemble-prompt` 输出与上游 `serializeOdNextPromptBundleV2` 逐字节相同（87027 字节） |
| 生产轮消息 | `compose-production-turn` 与上游 `composeOdNextMarkerProductionTurn` 逐字节相同（7213 字节） |

## 单元索引（484 个，来自 `ANALYZE.md`）

不再作为施工计划（ADR-011）。用途有二：

1. **目录**：要知道某段代码属于哪个能力层时查这里。
2. **风险索引**：`ANALYZE.md` 的 Risk guide（正则特性、Intl、日期解析、数字格式化、插入顺序）
   是每个纯函数单元迁移时必须逐条检查的清单。

归属规则：

| 上游位置 | 归属 |
| --- | --- |
| `packages/contracts/src/prompts/`、`craft.ts`、`plugin-runtime` 的 skill/资产解析 | `od-core` |
| `apps/daemon/src/strategies/` | `od-flow` |
| `run-write-evidence`、`question-form-detect`、runtimes 的交付有效性判定 | `od-verify` |
| `apps/daemon/src/critique/` | `od-jury` |
| daemon 路由、SSE、sqlite 访问 | `od-server` |
| `apps/web`（UI）、`packages/components` | 保留为前端产物，由 `od-shell` 加载 |
| `apps/desktop`、`apps/packaged`、`tools/pack`、`tools/dev`、`tools/serve`、`shells/` | 被 Tauri 取代，不移植 |
| 媒体与文档管线 | 本期不做（ADR-010） |

## 插件域（2026-12-03 落地）

| 模块 | 对应上游 | 职责 |
| --- | --- | --- |
| `plugin/manifest.rs` | `plugin-runtime/{parsers/manifest,adapters/agent-skill,merge}.ts` + `contracts/plugins/manifest.ts` | 解析、SKILL.md 适配、深合并、**zod 键序重建** |
| `plugin/record.rs` | `plugins/registry.ts` | 目录 → 记录、`installed_plugins` 读写 |
| `plugin/trust.rs` | `plugins/trust.ts` | trust 默认值与 capability 解析 |
| `plugin/bundled.rs` | `plugins/bundled.ts` | 启动扫描、内容摘要、prune |
| `plugin/preview_bakes.rs` | `plugins/plugin-preview-bakes.ts` | `manifest.od.bakedPreview` |
| `plugin/marketplaces.rs` | `plugins/{marketplaces,marketplace-seed}.ts` | 种子市场、键序归一、entries 合成 |
| `plugin/installer.rs` | `plugins/installer.ts` | 安装 / 卸载 / 升级 / 信任 |
| `plugin/apply.rs` | `plugins/apply.ts` | 输入校验、摘要、pipeline 解析 |
| `plugin/routes.rs` `plugin/routes_write.rs` | `routes/plugins/{index,assets,marketplaces}.ts` | 20 条 HTTP 路由 |
| `plugin/schema.rs` | `plugins/persistence.ts` | 3 张表 + 1 个后加列 |

**键序是硬契约**：上游 zod 会按 schema 定义顺序重建对象，`installed_plugins.manifest_json`
里以 `specVersion` 开头而非原文的 `$schema`。重排必须发生在**合并之前**（先解析 sidecar，
再把 adapter 深合并进去），否则 adapter 补的键会跑到中间。

## 未决问题

1. 性能目标值需实测校准：现暂定冷启动 < 2s、常驻 < 300MB、打开已有项目 < 1s。
2. `od-server` 的 HTTP 面边界待测绘：daemon 312k 行里哪些属于路由与 SSE，哪些属于媒体/市场等外围。
3. 前端 `apps/web` 中依赖 Node/Next 服务端能力的部分（如 SSR-only 的路由）在 Vite 静态化后如何等价，待勘查。

## 排期：四个域的落地方案（2026-12-03 改判）

四域由「不做」改为「要做」，顺序：**工作区/协作 → 媒体 → 记忆 → 市场**。
每域照旧遵守：先 `app record` 录上游真值 → 实现 → `app replay`。

### 市场

| 面 | 做法 |
| --- | --- |
| 官方目录（离线） | `assets-vendor/plugins/registry/`（官方 419 条 + 社区 5 条种子）启动时灌进 `plugin_marketplaces`；`GET /api/marketplaces` 直接读库 |
| 随包插件目录 | `assets-vendor/plugins/_official/` 478 个插件，启动扫描进 `installed_plugins`（幂等、摘要稳定时间戳） |
| 读面 | `GET /api/plugins`、`/:id`、`/:id/preview`、`/:id/example/:name`、`/:id/asset/*`、`GET /api/marketplaces*` 已通 |
| 写面（允许联网） | `POST /api/marketplaces`（仅 `https://`）、`/:id/refresh`（种子优先读本地文件）、`/:id/trust`、`DELETE /api/marketplaces/:id` |
| 安装 | 本地目录 + 目录条目登记已通；zip / 远程 git / 远程 archive 见 `docs/Extensions.md` EXT-003 |
| 本轮不做 | 插件分享/发布链（`share-tasks`、`publish-github`）、`events/stats/doctor/plugin-candidates` |

### 记忆

| 面 | 做法 |
| --- | --- |
| 存储 | 本地 Markdown on disk（上游 `<data>/memory/`）+ 索引与检索 |
| 事件 | `GET /api/memory/events` SSE（常挂，无事件不发） |
| 抽取分层 | 本地 CLI（与聊天同一 agent）优先 → provider 直连（anthropic/openai/azure/google/ollama）兜底 → 环境凭据 |
| 本项目扩展 | `pi` 接入本地 CLI 抽取（上游 allowlist 只列 claude/codex/opencode），见 `docs/Extensions.md` |

### 工作区（本地等价物）

只做本地语义：项目位置、项目归属、目录扫描认领；成员/邀请/在线状态/评论中继不做。

### 媒体

先做本地管线（配置、任务、缩略图；`ffmpeg` 可选），云端 AI provider 后置。

## 不做

完整清单与重新评估条件见 `rust/SURFACE.md`。摘要：

- **发布链路**：真部署（Vercel / Cloudflare Pages）、对象存储、公开发布、社交分享。
- **遥测上报**：`/api/analytics`、`/api/metrics`、`/api/observability`、`/api/attribution`。
- 应用外壳中由 Tauri 取代的部分：Electron、`apps/packaged`、`tools/pack`、`tools/dev`、`tools/serve`、`apps/web/sidecar`、`shells/terminal`。
- 实现方式：Node/Bun 常驻进程、Electron、Next SSR、napi 绑定。

> 旧摘要里「插件市场、记忆、协作、媒体不做」已于 2026-12-03 作废（ADR-014）。
