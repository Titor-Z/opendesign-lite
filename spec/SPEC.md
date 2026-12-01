# opendesign-lite

OpenDesign 的「UI 设计」核心，用 Rust 重写成 CLI。只有一条链：

```
brief → 计划(plan) → 自动生产(production) → 落盘 artifact
```

对标上游 OD Next 策略：计划阶段给出设计方向与约束，末尾单独一行
`<od-production-ready key="…" />`；host 检测到就**自动**进入生产，用户不确认、不重提。
生产阶段一次性写对，写完即交付（ship-on-write）；**禁止任何后置评审**——截图、渲染、
预览、Playwright、验收子任务、修复轮，全部不做。质量靠写作时的约束，不靠生成后的检查。

Tauri 桌面壳后续再包这层二进制；CLI 是契约，也是唯一被 `spec check` 验收的表面。

## The flow（不可省略的部分）

1. 先读 profile 对应的 Skill 正文，再规划。
2. 计划用散文写：目标、交付物、设计方向、有序步骤、关键假设、剩余约束。
3. 只有真正卡住才问；其余用假设推进。不请用户批准一个已经能执行的计划。
4. marker 必须是最后一行、单独成行、精确形式；不得出现在代码块、引用或行内混排里。
5. 生产一次写对；写完即交付；不做后置检查，不声称做过没做的检查。

## Inputs

只吃命令行参数与 stdin；不依赖外部内容目录（prompt 资产编译进二进制）。

- `opendesign-lite profiles`
  列出内置 task profile，按字母序，每行一个。
- `opendesign-lite check-marker --key <key> [--text <text>]`
  校验一段计划文本是否以合法的 production marker 收尾。`--text` 省略时从 stdin 读。
- `opendesign-lite assemble-prompt --profile <name> [--brief <text>] [--design-system <dir>] [--key <key>] [--snapshot <uuid>] [--agent <id>] [--locale <tag>] [--session-mode <mode>] [--head <n>]`
  按固定顺序拼接 prompt 并打印到 stdout，**与上游 `serializeOdNextPromptBundleV2`
  逐字节一致（含无尾换行）**：
  execution-and-security → native-filesystem-execution → discovery-and-planning → core → orchestration
  → task skill →（可选）design system → plan output →（可选，给了 `--key` 时）production gate。
  `--snapshot` 缺省为 nil UUID（CLI 没有上游的运行态快照）。`--head <n>` 只打印前 n 行。
- `opendesign-lite compose-production-turn --key <key> [--done-key <key>] [--task <id>] [--index <n>] [--locale <tag>]`
  打印生产轮真正发给 agent 的消息：上游 `composeOdNextMarkerProductionTurn` 的
  `<open_design_request_turn schema="open-design.od-next-request-turn/v1" …>` 信封，
  payload 为固定续跑指令 + `renderChatTurnHostProtocolInstructions(key, 'od_next_production', locale)`。
- `opendesign-lite run --brief <text> --out <dir> [--agent <cmd>] [--profile <name>] [--design-system <dir>] [--locale <tag>]`
  （里程碑 2）两阶段：先 plan，读到合法 marker 后自动进入 production。
  默认后端 `pi`（1.5.0，`--print` 非交互）。传输方式：Windows argv 上限 32K，90KB 的 prompt
  不能走命令行，所以写临时文件后走 `--append-system-prompt <file>`；brief 走 stdin。
  两轮共用同一个 `--session-id`，即上游「同一 native session 续跑」的等价物；生产轮的
  用户消息是 `compose-production-turn` 打印的那条 request-turn XML，**不再把计划正文拼进
  消息**。因为 `pi` 每次进程重建 system prompt，生产轮使用冷启动语义：重发同一份稳定
  bundle，但不带 request gate（上游 `composeColdProductionBundle` 同样剥掉它）。

## Outputs

- 正常输出走 stdout，每行一条。
- `run` 在 `--out` 下写 `plan.md` 与 `index.html`；`index.html` 是唯一交付物。
- 退出码：`0` 成功；`1` 运行失败（agent 非零、或计划未产出 marker）；`2` 输入或校验错误。

## Errors

- `check-marker` 拒绝时：stdout 打印 `REJECT: <reason>`，退出码 `2`。
  reason 取值：
  `not-tag`（没有控制行）、`fenced`（在代码块里）、`quoted`（引用、缩进代码或行内代码里）、
  `not-a-control-line`（控制词散落在普通行里）、`long-line`（超长行被折行保护）、
  `malformed`（缺 `>`、控制行不完整）、`key-mismatch`（key 不匹配）、
  `not-final`（不是最后一行）、`empty-plan`（只有控制行、没有计划正文）。
  为避免行为漂移，解析器接受上游同款的少量格式漂移：tag 贴在末句尾部、缺自闭合斜杠或闭合引号、
  以及裸控制行；但不接受失效/过期 key、引用、代码块、非末行，也不接受只有控制行没有计划正文。
- `check-marker` 通过时：stdout 打印 `ACCEPT`，退出码 `0`。
- 未知 profile：`error: unknown profile: <name>`，退出码 `2`。
- 其他可预期失败：`error: <reason>`，退出码 `1`。

## Out of scope

- 任何 UI 渲染（Tauri 壳后续单独做）。
- 市场 / 插件 / 计费 / 媒体管线（ffmpeg、音频、视频）/ MCP / 协作 / 分析 / onboarding。
- 19 种语言；先 zh-CN 与 en。
- 后置评审：截图、渲染、预览、Playwright、验收子任务、基于检查的修复轮——明确禁止。
- 首个里程碑之外的 profile；只留 `discovery` 与 `prototype`。

## Open questions

- [x] 第一个接的 agent CLI 是哪个（claude / codex / 其他）？决定 argv 与 stdin 约定: `pi` 1.5.0，`pi -p --mode text`；prompt 走文件不进 argv。
- [x] 设计系统由用户显式指定，还是按 brief 自动挑？决定 plan 阶段是否要读全部 `DESIGN.md`: 自动挑——先按 brief 匹配 `DESIGN.md` 的名字与描述，命中 1 个；`--design-system` 可覆盖。plan 阶段只读命中的那一个，不读 153 个。
