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

## 未决问题

1. 性能目标值需实测校准：现暂定冷启动 < 2s、常驻 < 300MB、打开已有项目 < 1s。
2. `od-server` 的 HTTP 面边界待测绘：daemon 312k 行里哪些属于路由与 SSE，哪些属于媒体/市场等外围。
3. 前端 `apps/web` 中依赖 Node/Next 服务端能力的部分（如 SSR-only 的路由）在 Vite 静态化后如何等价，待勘查。

## 不做

完整清单与重新评估条件见 `rust/OUT-OF-SCOPE.md`。摘要：

- 媒体与文档管线：`ffmpeg`、`pptxgenjs`、`pdf-lib`、`remotion`、`sharp`（ADR-010）。
- 应用外壳中由 Tauri 取代的部分：Electron、`apps/packaged`、`tools/pack`、`tools/dev`、`tools/serve`、`apps/web/sidecar`、`shells/terminal`。
- 产品功能：插件市场、计费、协作、分析埋点、onboarding、宠物、多语言（先 zh-CN 与 en）。
- 实现方式：Node/Bun 常驻进程、Electron、Next SSR、napi 绑定。
