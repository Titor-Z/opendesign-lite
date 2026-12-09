# Decisions

> 进度真相源为根 `AGENTS.md`。本文件只存决策档案（ADR），不承担进度登记职责。

ADR 按顺序编号，永不重排；决定改了写新的 ADR 作废旧的。

## ADR-001: 目标是把 OpenDesign 重写成纯 Rust，上游只做参考

Status: accepted (2026-12-01)

Context: OpenDesign（`D:/open-design`，v0.27.3）在旧笔记本上是性能负担。
用户要的是同一套产品行为，用 Rust 重写后跑得动。
`rust-anything analyze D:/open-design --whole-app` 给出 484 个单元、773k 行 TS、
220 ready / 209 caution / 13 blocked / 42 keep。

Decision: 以上游为唯一真值来源，逐单元迁移到 Rust；不并行维护两套实现语义。

Consequences: 任何「更优雅」但不等于上游行为的实现都要先当 bug；
上游改动要通过重新生成 golden 来发现，靠 benchmark 说服人。

## ADR-002: 范围分两步 —— 先 OD Next 主链，再 Design Jury

Status: accepted (2026-12-01)

Context: 上游有两个零耦合的子系统：
- OD Next 主链（`packages/contracts/src/prompts/od-next-strategy.ts`）——
  plan → 自动 production → ship-on-write；它用
  `FORBIDDEN_POST_BUILD_SEMANTICS` 明令禁止后置评审，stage 契约锁死
  `discovery → plan → generate`。
- Design Jury / Critique Theater（`apps/daemon/src/critique/`，3482 行）——
  多评委面板、maxRounds、scoreThreshold、`<CRITIQUE_RUN>/<PANELIST>/<SHIP>` 协议、
  SQLite 持久化、conformance ratchet。它是独立 feature，不在主链里。

Decision: 先把 OD Next 主链接到字节等价（`opendesign-lite` 现有代码就是这个单元），
再把 Design Jury 作为第二个独立单元迁。两者不混在一个 `gate` 里。

Consequences: 「review/审查」不是主链的一部分，任何把它塞进 production 轮的想法
都会破坏上游主链行为。

## ADR-003: 等价标准是 prompt 字节级一致

Status: accepted (2026-12-01)

Context: prompt 是发给模型的东西，一个字符变了模型行为就可能变。
上一版只对齐了 `assemble-prompt --head 1` 一行，于是残留 5 处差异没被发现。

Decision: `assemble-prompt` 输出必须与上游 `serializeOdNextPromptBundleV2` 逐字节相同
（含无尾换行）；生产轮消息必须与 `composeOdNextMarkerProductionTurn` 逐字节相同。
验证方式见 DECISIONS 末尾「怎么验」。

Consequences: CLI 的「输出末尾加换行」惯例在这里被覆盖；
`--snapshot` 必须可传，否则 `applied_snapshot` 永远不等于上游。

## ADR-004: 真值来自跑起来的上游，不是抄源码

Status: accepted (2026-12-01)

Context: 手抄常量会产生漂移（上一版 `strategy_version` 抄成了 task profile 的版本，
comment-identity 指令整段是旧文案，`<od-next-step>`/`<od-artifact-focus>` 标签名根本不存在）。

Decision: 用 `parity/` 里的脚本从上游源码生成 golden，再 diff：
- `parity/extract-assets.mjs` —— 拷贝随 prompt 一起发布的资产
- `parity/extract-contracts.mjs` —— 拷贝 continuation 轮需要的 contracts 模块
- `parity/harness.ts` —— 打印上游 plan 轮 bundle
- `parity/turn-harness.ts` —— 打印上游生产轮（host protocol + request turn + cold bundle）
Node 需要 `--experimental-transform-types`（`--experimental-strip-types` 挂在
`canonical-xml.ts` 的参数属性上）。

Consequences: 上游 `node_modules` 未安装、本机 Node 22 而 `engines` 要求 24，
`app record`/`app replay` 这条更强的路径暂时用不了；先靠 parity 脚本 + trycmd case。

## ADR-005: 设计规范与审查按波次纳入

Status: accepted (2026-12-01)

Context: 「设计规范」分散在三处：`craft/` 13 条（`apps/daemon/src/craft.ts` 按 skill
声明注入）、`design-systems/` 154 套 DESIGN.md、`plugins/_official/atoms/` 13 个 skill。

Decision: 波次为 craft → design-systems 选择器 → atoms（含 critique-theater）。

Consequences: `craft.ts` 在 analyze 的 start_here 里排第 3（73 行、2 个测试、readiness 98），
是天然的第一个真迁移单元。

## ADR-006: 移植代码放在独立仓库 `D:/opendesign-lite`，不放进上游 `rust/`

Status: superseded-by: 无（记录性偏离）

Context: `rust-anything` 的 whole-app 流程默认移植产物在 `<原仓库>/rust/`
（`MAP.md`、`DECISIONS.md`、单元 crate、`app/` crate）。本项目的原仓库是上游
`D:/open-design`，它会随上游更新而变动，把移植产物写进去会污染参考基线。

Decision: 移植产物留在 `D:/opendesign-lite`，`rust/` 子目录承载 `MAP.md`、
`DECISIONS.md`、`ANALYZE.md`、`research/`。离开默认布局是已知偏离。

Consequences: `rust-anything map --write`、`app wire` 这类假设产物在原仓库内的命令
不能直接用，需要显式路径或手工维护 map。

## ADR-007: 放弃 napi-rs 桥接，运行时零 Node/Bun

Status: accepted (2026-12-02)

Context: rust-anything 的默认路线是 napi-rs 绑定，在原仓库内就地替换单个单元。
这种方式保留 Node 应用，Node、Electron、Next 仍然启动，性能目标不成立。

Decision: 不做 Node 内嵌 Rust。技术取舍阶栞：纯 Rust → Rust + wasm → Rust 核心 + 极薄 JS 适配；
Node/Bun 仅限构建期，发布物不含 `node` 与 `node_modules`。

Consequences: `record`/`diff`/`gate` 只用于纯函数单元，不建桥；
等价性靠 `parity/` 生成的 golden 做逐字节比对。

## ADR-008: 核心四关注点独立成 crate

Status: accepted (2026-12-02)

Context: 项目价值集中在提示词与规范资产、调度与控制、验收、评审四项；
上游对应体量约为 `contracts` 提示词子集 + `od-next`/`task-store` 6.4k 行 + 验收约 300～500 行 + `critique` 3482 行。
其余 80 万行是界面、打包、市场、媒体、多语言等外围。

Decision: 按能力层拆为 `od-assets`、`od-core`、`od-flow`、`od-verify`、`od-jury`、`od-server`、`od-shell`，
依赖方向单向：`shell → server → flow → verify/jury → core → assets`。

Consequences: 484 个源码单元不再作为施工计划，仅作索引（ADR-011）。

## ADR-009: 验收层集中到单一 crate（结构偏离）

Status: accepted (2026-12-02)

Context: 上游的交付有效性判定分散在 `run-write-evidence.ts`、`question-form-detect.ts`
与 `runtimes/runs.ts`、`chat-run-records.ts`、`server.ts`、`automatic-simple-production.ts` 中。
分散是历史原因，不是语义需求。

Decision: Rust 侧集中到 `od-verify` 一个 crate，行为一比一，文件结构不照拄。

Consequences: “结构不照拄”属于已知偏离，需在验收矩阵中逐条列出行为对应关系，
避免集中后遗漏分支。

## ADR-010: 媒体与文档管线本期不做

Status: accepted (2026-12-02)

Context: `ffmpeg`、`pptxgenjs`、`pdf-lib`、`remotion` 在 rust-anything 的依赖表中均为 `unknown`，
属于独立产品能力，与核心设计链路无耦合。

Decision: 本期不迁。将来以 Rust 库或外部二进制 sidecar 接入，仍不引入 Node。

Consequences: 带媒体输出的场景在本期不保证可用，需在文档中明示。

## ADR-011: 484 个单元降级为索引

Status: accepted (2026-12-02)

Context: `analyze --whole-app` 输出 484 个单元、八个 wave，按 package 排序，最小单元 27 行。
按此推进会在可见收益前消耗数月。

Decision: 单元清单仅作目录与风险索引；施工按能力层与验收矩阵推进。

Consequences: `rust/MAP.md` 以能力层为主表，单元清单作为附表。

## 怎么验（可复制）

```powershell
cd D:\opendesign-lite\parity
node extract-assets.mjs
node extract-contracts.mjs

# plan 轮 bundle
node --experimental-transform-types harness.ts `
  --brief "Build a one-page landing page for a coffee shop." --profile prototype `
  --key 5e819e50c013db87 --snapshot 11111111-1111-4111-8111-111111111111 > up.xml
..\target\debug\odr-prompt.exe assemble-prompt --profile prototype `
  --brief "Build a one-page landing page for a coffee shop." --key 5e819e50c013db87 `
  --snapshot 11111111-1111-4111-8111-111111111111 > rust.xml
diff up.xml rust.xml

# 生产轮消息
node --experimental-transform-types turn-harness.ts --key 5e819e50c013db87 `
  --task task-execution-1 --index 1 --bundle up.xml --plan plan.md > turns.txt
..\target\debug\odr-prompt.exe compose-production-turn --key 5e819e50c013db87 `
  --task task-execution-1 --index 1 > rust-turn.txt
```

2026-12-01 两组 diff 均为空（plan 轮 87027 字节，生产轮 7213 字节）。

---

## ADR-012 验收流程偏离 rust-anything 规定的流程（已知偏离，附补救路径）

**日期**：2026-12-02

**现状**：该工具规定一个单元算完成的判据是 record（从原实现录行为）→ diff（N/N）→ bench → shadow → **gate 通过**；整机迁移用 app_record / app_replay / app_wire / app_lift / app_drift；用户纠正过的行为进 rules --add，有意差异进 known-diffs.jsonl。

**我们实际做的**：
1. 5 个纯函数核心（craft / 流式过滤 / 解析器 / 评分 / 验收判定）：手写 golden harness，期望值由上游真实代码产出。质量等价于 record+diff，但没有走工具契约：无 crate 脚手架、无 cases.jsonl、无 gate。
2. 服务层（HTTP/SSE）：只有单元测试与自写旅程脚本，从未录制原实现。

**为什么偏离**：
1. 工作区是手搭的，未用 bridge 生成 crate，因此没有 rust-anything.json，record/diff/gate 无对象可跑。
2. 原实现（Node daemon）在本机跑不起来：pnpm install 在 better-sqlite3@12.10.0 失败（node-gyp 缺 MSVC 工具链，Node 24 无预编译包）。无运行的原实现 → app_record 无从录制 → gate 无从判定。

**后果**：gate 从未对任何单元通过过；服务层的已对齐只有代码阅读与自写测试支撑，没有录制证据。

**补救路径**：
1. 用 Node 22 LTS（有 better-sqlite3 预编译包）重装上游依赖，再 app_record 录制端点，以 app_replay + gate 作为服务层完成判据。
2. 若原生模块始终装不上：在容器里跑上游 daemon 录制一次，结果作为 fixture 入库，之后离线 diff。
3. 纯函数核心保留 harness，但在 ACCEPTANCE 里标注：以 harness 代替 record/diff，未过 gate。
4. 从现在起，用户每次纠正行为都用 rules --add 累积。

**状态**：偏离已知并记录；补救第 1、2 条尚未执行。

---

## ADR-013 服务层改用 rust-anything 的 front-door + wire 接管（提案，待执行）

**日期**：2026-12-02

**背景**：`rust-anything analyze D:/open-design` 的结论已入库（`rust/ANALYZE-UPSTREAM.md`）：
31 个包 / 1926 源文件 / 77 万行，切成 **484 个单元**，其中 220 ready、209 caution、13 blocked、42 留在源语言。

**问题**：服务层是我**手写**的（`crates/od-server`），没有走工具的接管机制。后果：
1. 没有 fallback：没实现的端点直接 501，页面因此不完整；
2. 没有 kill switch：任何一处行为分歧都只能改代码；
3. 没有 `gate`：单元级"算完成"的判据始终缺失（见 ADR-012）。

**提案**：改用工具规定的整机迁移路径。

| 步骤 | 命令 | 结果 |
| --- | --- | --- |
| 1 | `rust-anything app front-door D:/opendesign-lite` | 生成 `rust/app`（axum），**未接管的每条路由代理到原实现**，并有 kill switch |
| 2 | 把手写端点拆成单元，逐个 `bridge` → `record` → `diff` → `gate` | 每个单元拿到 `cases.jsonl` 与 gate 结论 |
| 3 | `rust-anything app wire <unit>` 逐个接管路由 | 该路由改走 Rust，其余仍走代理；每次 `wire` 后 `app replay` |
| 4 | 全部单元过 gate、replay 通过且 fallback 率为 0 | `app lift` 去掉代理与 kill switch，成为纯 Rust 单二进制 |

**收益**：页面立即完整（未移植的路由代理到原实现），移植过程可回退，且每个单元有录制证据。

**代价与风险**：
- 过渡期运行时**需要 Node**（跑原 daemon）——与"运行时零 Node"的终态冲突，但这是迁移路径，`lift` 之后消失；
- `rust/app` 与现有 `crates/*` 并存，需要在 `lift` 时合并；
- 已手写的 20 个端点要重做成"单元 + wire"，有重复劳动；
- 需要原 daemon 常驻（本机已可运行，见 `rust/REPLAY.md` 的复现步骤）。

**不采用的理由（若最终不做）**：若产品只需要"能用"而不需要"逐步替换"，手写路线更直接；
但那样就必须接受 ADR-012 里记的现状：服务层没有 gate 证据。

**状态**：**已否决**（2026-12-02，用户裁定）。

**否决理由**：`front-door` 的未接管路由**在运行时代理到原实现**，意味着发布物运行时需要 Node。
这与产品要求直接冲突：**Node 只允许出现在测试期**（抓原实现的行为），不允许出现在应用运行时。
用户原话：Node 只是作为测试的时候用，来抓原 APP 的实现和对齐，但最后要用 Rust 实现。

替代方案见 ADR-014。

## ADR-014: 工具定位、验收边界与四域范围改判

Status: accepted (2026-12-03)

Context: 2026-12-03 的一轮修复里，把「资源详情页三条 501」误扩大成「全项目 1:1」：
重录了 35 条用例、开始改 `kind`/`mime` 分桶与 `artifactManifest`，并用 `app_drift`
的 `port regression` 判词反推需求。用户指出两件事：工具只是手段；范围由人定。

Decision:

1. **工具定位**：`rust-anything` MCP 只负责拆分任务与单步验收证据
   （`analyze` / `app_record` / `app_replay` / `record` / `diff` / `gate`）。
   做什么、不做什么、做到什么程度，由 `AGENTS.md` 与 `rust/SURFACE.md` 决定。
   工具的 `1:1`、`port regression`、`gate` 红项只是「与上游不同」的事实，
   不自动等同产品需求；有意偏差登记到 `docs/Extensions.md` 或 `rust/REPLAY.md`。
2. **发布链路仍不做**：`POST /api/projects/:id/deploy`、`/api/deploy/*`、
   `/api/objects`、`/api/public-file-stops`、`/api/social-share`、遥测上报。
3. **四个域改判为「要做」**：工作区/协作、媒体、记忆、市场
   （原 `rust/SURFACE.md` 的「整域不做」作废）。
4. **市场允许联网**：官方目录同时提供打包快照与远端拉取；第三方市场
   （`POST /api/marketplaces`、`/:id/refresh`）允许网络，仅接受 `https://`。
5. **记忆抽取分层**：与上游一致——本地 CLI（与聊天同一个 agent）优先，
   provider 直连兜底，最后才是环境凭据。默认值就是设置页的「与聊天一致」。

Consequences: 范围不再由工具默认值决定；有意偏差有登记处；四个域进入排期。
