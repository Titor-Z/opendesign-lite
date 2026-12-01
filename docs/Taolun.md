# 讨论记录

会议记录员口吻：陈述句、知识点式、重点提炼，剔除情感语句与语气词。
每条记录含 `TaolunID` 与 `TodoIDS[]`，与 `AGENTS.md` 进度看板互相追溯。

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
