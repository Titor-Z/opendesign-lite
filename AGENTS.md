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
| TD-65362cab-d42a-402a-923c-a44ceb5877b6 | M0 性能基线量化 | 在老笔记本上测冷启动秒数、空项目常驻内存、打开已有项目秒数三项数字，与上游 `556ccc524a` 一并记录；三项数字齐全即验收 | TL20261201T224500 |
| TD-7bd5d9b2-dac1-4c29-969d-14aa937345de | TD-ENV 上游运行环境准备（已降级） | 仅在需要跑上游 e2e 回归时执行：用 corepack 或 mise 启用 pnpm 10.33.2 与 Node 24，或工作副本中用 bun 1.4.4 补 `workspaces`；上游仓库保持只读 | TL20261202T020257 |
| TD-384a1b3c-c46a-460f-a027-78e5f4cc378a | od-shell 壳与前端 | 能力层：Tauri 2 包 WebView 加载 Vite 静态产物；前端 React 代码不改；构建期才用 Node；冷启动 < 2s 即验收 | TL20261202T020257 |
| TD-3ea459b1-82e8-4d17-a95d-d391d76f3fa3 | od-core 与 od-assets | 能力层：提示词渲染、skill 选择、craft 注入、设计系统匹配，资产编译期嵌入；与上游逐字节一致即验收 | TL20261202T020257 |
| TD-991e3823-a9c2-421d-bc7e-854c637797d6 | od-flow 调度与控制 | 能力层：`od-next/` 与 `task-store`（约 6.4k 行）的状态迁移、marker 结算、续跑、冷启动；状态序列逐字段一致含逆境即验收 | TL20261202T020257 |
| TD-c6af8165-4f0a-4458-8f31-63336c5bdc96 | od-verify 验收 | 能力层：写盘证据、交付有效性、截断与未完成判定、提问即否决、结算事实；同一模型输出得同一结论即验收 | TL20261202T020257 |
| TD-85349048-f741-4c77-8842-43b37af0902a | od-jury 评审 | 能力层：Design Jury 状态机、协议解析、打分与持久化；用上游 5 个 canonical fixture 回放，同轮次同分数同终态即验收 | TL20261202T020257 |
| TD-a60a1038-5450-4ba5-971c-6ce12dcbf7f0 | od-server 后端 | 能力层：axum + rusqlite 承接 daemon HTTP/SSE；与 Node daemon 同请求双跑，一致率 100% 后切换 | TL20261202T020257 |
| TD-8e27ad34-84e0-4bed-afc6-f64923ca3918 | 前端重计算 wasm 化 | 大 diff、缩略图批处理等重计算走 wasm；包体与常驻内存对比达标即验收 | TL20261202T020257 |

### 已完成

| TodoID | TodoName | TodoContent | TaolunID |
| --- | --- | --- | --- |
| — | — | — | — |

### 已发布

| TodoID | TodoName | TodoContent | TaolunID |
| --- | --- | --- | --- |
| TD-c0a29991-b799-4eb9-970a-363d931e9da3 | TD-DOC 文档体系落地 | 建 `AGENTS.md`、`docs/Taolun.md`、`docs/Release.md`、`CHANGELOG`，并回填已有讨论与路线 | TL20261202T010000 |
| TD-a99ebb2b-5bf2-4cbe-8480-de73c3b64b3b | TD-GIT 版本库初始化 | 本地 `git init`，`AGENTS.md` 与 `docs/` 全量入库，首次提交完成 | TL20261202T015000 |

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
| Rust 字符串偏移 | 上游 TS（UTF-16 下标） | JS 的字符串下标是 UTF-16 码元，Rust 是 UTF-8 字节偏移。上游 `findQuestionFormCloseTag` 返回下标；直接对拷会得到错位值（`İ` 占两个字节），必须在类型上区分并按字节切片。 | TL20261202T023000 |
| Rust `regex` 缺少 lookaround | regex 1.x | 上游用零宽前瞻表达「标签名后必须紧跟空白、`/` 或 `>`」（`critiqueGrammarTagPattern`、`od-card` 开标签）。Rust `regex` 不支 lookaround，需改写为等价形式：`(?:[\s/][^>]*)?>` 或匹配后手工校验边界字符。 | TL20261202T024000 |
| Node 对照环境缺 `zod` | 上游 `packages/contracts` | `contracts/critique.ts` 顶层 `import { z } from 'zod'`，未装依赖时整个文件无法导入。**已解决**：`parity/` 内 `pnpm add zod@3.25.76`（与上游 `packages/contracts/package.json` 同一版本），只用于生成 golden，不进发布物；`parity/node_modules/` 已入 `.gitignore`。 | TL20261202T024000 |
| 副本目录层级 | 上游 `apps/web` | `src/index.css` 用 `../../../packages/components/src/styles.css` 这种跨包相对导入。副本必须保留 `apps/web` 这一层（`web-vendor/apps/web/src`），压成 `web-vendor/web/src` 会让相对路径指到仓库外，构建报 ENOENT。 | TL20261202T100000 |
| pnpm 12 拦截构建脚本 | pnpm 12.25.1 | `ERR_PNPM_IGNORED_BUILDS` 会让 `pnpm install` 直接失败（esbuild 的 postinstall 被拦）；`package.json` 的 `pnpm.onlyBuiltDependencies` 已不再被读取。前端依赖改用 **npm** 安装。 | TL20261202T100000 |
| 副本内裸导入解析 | Node 模块解析 | `web-vendor/**` 里的文件向上找不到 `node_modules`。做法：`web-vendor/node_modules` 建目录联接（junction）指向 `web-vite/node_modules`，一次解决，不必逐包安装。 | TL20261202T100000 |
| Vite 别名要一条通配 | 上游 import 形态 | 上游大量 `@open-design/contracts/analytics` 这类子路径导入；逐个包写别名会连续失败（contracts → release → platform）。用 `^@open-design/([a-z][a-z0-9-]*)(/.*)?$` 一条正则映射到 `web-vendor/packages/$1/src$2`。 | TL20261202T100000 |
| Node.js | v24.23.0 与 v22.23.4 并存 | 本机存在两份 Node 运行时：pnpm 自带的 `AppData/Local/pnpm/bin/node.exe` 与 pi 自带的 `AppData/Local/pi-node/current/node.exe`。同一 shell 内不同时机可能解析到不同版本，
真值生成与回放脚本必须在开头打印 `process.version` 并写入记录。 | TL20261202T022000 |
| pnpm / Node engines | 本地 pnpm 12.25.1，上游 pin 10.33.2 | 上游 `engines` 要求 pnpm `>=10.33.2 <11`，本地 12.x 超出上界。应通过 corepack 或 mise 使用仓库固定版本，不以全局版本执行 install。 | TL20261202T022000 |
| 包管理器可替换性 | bun 1.4.4、pnpm 10.33.2 | 上游锁定的 pnpm 版本不是硬约束，安装器可替换。但上游将 `packages`、`overrides`、`onlyBuiltDependencies` 写在 `pnpm-workspace.yaml`，bun 需要在 `package.json` 声明 `workspaces` 才能链接子包；该修改只能在拷贝出的工作副本中进行，上游仓库保持只读。行为真值由代码与资产生成，与安装器无关。 | TL20261202T015517 |

超过 20 条时拆到 `docs/Pitfalls.md`，本文件保留指针。

## 3.1 范围边界

不做的接口与能力见 `rust/SURFACE.md`：它回答「哪条 501 该补、哪条该放着」。
新增或删除 501 路由前先查这张表；不做的域不做空数组占位。

## 4 开发规范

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
