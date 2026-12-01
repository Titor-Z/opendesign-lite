# MAP — OpenDesign → Rust

> 进度真相源为根 `AGENTS.md`。本文件是 rust-anything 的工具产物（单元状态快照），
> 不承担进度登记职责。决定档案见 `DECISIONS.md`。

移植产物跨会话的落点。事实在 `ANALYZE.md`，决定在 `DECISIONS.md`；
本文件只记目标、单元状态和未决问题，不复制它们。

## 目标

用纯 Rust 重写 OpenDesign（`D:/open-design`，v0.27.3，commit `556ccc524a`），
行为与上游一致，性能能在老笔记本上跑。真值来自 `parity/` 生成的上游 golden。

## 布局偏离

单元 crate 与 `app/` crate 不放在上游 `rust/`，而放在本项目（见 ADR-006）。

## 单元

| 单元 | 状态 | 证据 |
| --- | --- | --- |
| OD Next plan 轮 bundle（`compose_prompt_bundle`） | **done** | 与 `parity/harness.ts` 输出 87027 字节逐字节相同 |
| OD Next 生产轮消息（`turn::compose_production_turn`） | **done** | 与 `parity/turn-harness.ts` section 1 的 7213 字节逐字节相同 |
| production marker 解析（`analyze`） | **done** | 25 个 accept/reject case + 与 `ProductionMarkerStream` 的规则对照；缺 question-form 门（见未决 3） |
| `run` 两阶段驱动 | **done（未对真模型跑过）** | `spec/cases/run-*` 用 `--fake-agent`；真跑需要 API key |
| profile 选择（按 brief 匹配） | **open** | 现在默认写死 `discovery` |
| design system 自动挑选 | **open** | 只有显式 `--design-system <dir>` |
| 冷启动 bundle（`composeColdProductionBundle`） | **open** | 契约已用注释记录，未实现；`pi` 每次都重建 system prompt，所以生产轮已按冷启动语义发不带 gate 的 bundle |
| `craft/` 13 条规范（`apps/daemon/src/craft.ts`） | **open** | analyze start_here 第 3 位 |
| `design-systems/` 154 套选择器 | **open** | |
| `plugins/_official/atoms/` 13 个 skill | **open** | 目前只内联了 3 个（direction-picker / discovery-question-form / todo-write） |
| Design Jury / Critique Theater（`apps/daemon/src/critique/`） | **open（第二子系统）** | ADR-002 |

## 未决问题

1. **性能目标要不要量化**：没有数字，「重写是为了快」无法验收。
   待定：冷启动、空项目打开、单轮生成、常驻内存各一个阈值。
2. **`run` 的 profile 默认值**：上游按 brief 匹配 `task-profile-mapping.md`；
   现在写死 `discovery`，对一个 prototype 需求是错的。
3. **`analyze` 缺 question-form 门**：上游 `markerMayContinue` 要求
   `countRenderableQuestionForms(visibleText) === 0`，也就是「计划里问了用户问题就不许
   带 marker」。Rust 目前只查 marker + 非空正文。
4. **`od-done` / `od-next` / `od-focus` 的下游消费**：CLI 只负责把它们发给模型，
   没有 UI 去解析。要不要在 `run` 里至少校验并落盘，待定。
5. **上游是否要装 `node_modules`（Node 24）**：决定能不能用 `app record` /
   `app replay` 这条更强的真值路径。当前 Node 22.23，`engines` 要求 `~24`。

## 不做

- UI 渲染（Tauri 壳后续单独做）。
- 市场 / 插件市场 / 计费 / 媒体管线（ffmpeg、音频、视频）/ MCP / 协作 / 分析 / onboarding。
- 19 种语言；先 zh-CN 与 en。
- 后置评审的「验收子任务、修复轮」：上游主链本身禁止（ADR-002）。
