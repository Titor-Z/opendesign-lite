# 身份与命名（Identity）

这份文档回答一个问题：**我们这个构建叫什么，为什么这么叫，改名要动哪几处。**

背景：本产品与上游 OpenDesign 长期共存于同一台机器。如果沿用上游二进制名 `od` 与 MCP 注册名
`open-design`，两边的编程助手配置会互相覆盖，用户也分不清工具列表里那一堆 `mcp__open-design__*`
到底来自哪一个安装。所以品牌保留、**可执行身份差异化**。

## 1. 四个名字，各管一件事

| 概念 | 值 | 出现在哪里 | 备注 |
| --- | --- | --- | --- |
| 界面品牌 `product.name` | `OpenDesign` | 网页标题、i18n 文案、帮助文档 | 已写进 19 个语言文件；这一层**不跟随改名**，改它等于重做文案 |
| 版本 `product.version` | `0.1.0` | MCP `serverInfo.version`、设置页 | 与 `Cargo.toml` 的版本独立维护 |
| CLI 二进制 `cli.bin` | `odr` | 用户终端、`install-info` 的 `command`、parity 脚本 | 避开 POSIX `/usr/bin/od`（octal dump） |
| 提示词 CLI `cli.promptBin` | `odr-prompt` | 提示词装配（`profiles` / `assemble-prompt` / `check-marker` / `run`） | 与服务端不是同一件事；两个 exe 同目录，名字不区分就会“敲错报 missing subcommand” |
| MCP 服务器名 `mcp.serverName` | `opendesigner` | 编程助手配置键、`serverInfo.name`、Codex 注册名 | 避开官方 `open-design` 键名互相覆盖 |
| 资源命名空间 `mcp.resourceScheme` | `od` | MCP resource URI：`od://skills/<id>/SKILL.md` | 只出现在协议内部，**不跟随改名** |

`resourceScheme` 保持 `od` 是刻意的：它不面向用户输入，改名只会让上游 `instructions` 文本、
工具描述、示例 URI 连带重写，收益为零。

## 2. 唯一来源：`project.config.toml`

仓库根的 `project.config.toml` 是这些值的**声明式唯一来源**。它被三处消费：

| 消费者 | 读取方式 | 能驱动什么 |
| --- | --- | --- |
| Rust 服务端 | `crates/od-server/build.rs` 解析该文件，生成 `OUT_DIR/identity.rs`（`include!` 引入） | MCP 名、产品名、版本、默认端口、默认项目根、资源命名空间 |
| 前端构建 | `web-vite/vite.config.ts` 经 `parity/lib/identity.mjs` 读取，注入 `define` | `__OD_MCP_SERVER_NAME__`、`__OD_CLI_NAME__`、`__OD_PRODUCT_NAME__` |
| 校验与脚本 | `parity/lib/identity.mjs` 的 `IdentityConfig` / `binaryPath()` | parity 脚本启动服务时的可执行文件路径、一致性断言 |

### 已知边界：Cargo 读不了外部文件

`crates/od-server/Cargo.toml` 的 `[[bin]] name` **必须手写**，Cargo 不支持从外部配置读取。
所以 `project.config.toml` 不是「改一处全生效」，而是「改两处 + 脚本兜底」：

- `[[bin]] name` 与 `cli.bin` 不一致时，`node parity/check-identity.mjs` 直接失败。

## 3. 各名字为什么这么选

### 3.1 二进制叫 `odr`

1. POSIX 系统自带 `/usr/bin/od`（octal dump）。上游自己在 `mcp-install-info.ts` 的注释里承认这件事，
   被迫在安装片段里写绝对路径绕开；我们没有历史包袱，直接换名更干净。
2. `odr` 短、可敲、与 `od` 视觉相近，老用户的心智迁移成本低。
3. 三个字母不容易与现有 CLI 冲突（`od`、`open`、`odx` 都有主）。

### 3.2 MCP 服务器叫 `opendesigner`

1. 编程助手会把服务器名拼进工具名（Claude Code 是 `mcp__opendesigner__list_projects`），
   这个名字会长期出现在 agent 的工具列表里，是用户实际感知到的「产品身份」。
2. 与官方 `open-design` 不同名 → 两份配置可以并存，`codex mcp add` / Cursor 不会互相覆盖。
3. 与二进制名不同（`odr` vs `opendesigner`）是刻意的：前者是命令，后者是协议身份，
   两者受众不同，不必强行一致。

### 3.3 品牌保留 `OpenDesign`

改品牌名要动：19 个语言包的文案、`web-vendor` 里所有 UI 字串、帮助文档、`assets` 里的预览图文字。
收益是「看起来更像自己的产品」，成本是「与上游的每次同步都产生大量文本差异」。
在当前阶段，这笔交易不划算；等产品要对外发布时再单独做一轮品牌重写。

## 4. 用哪个二进制：debug 还是 release

两个目录是**两个独立产物**，不会互相覆盖，而且内容可能差很远（debug 刚编译、release 还是上周的）。
所以不要凭目录名猜，按场景选：

| 场景 | 二进制 | 构建命令 |
| --- | --- | --- |
| 开发、调试、验收新功能 | `target/debug/odr.exe` | `cargo build -p od-server` |
| 性能基线（`parity/bench*.mjs`、`journey-page.mjs`）与发布 | `target/release/odr.exe` | `cargo build -p od-server --release` |
| MCP 安装片段（`/api/mcp/install-info`） | **正在运行的那个二进制自己** | 无需额外操作：`command` 取 `std::env::current_exe()` |

三条防坑规则：

1. **脚本不会猜**：`parity/lib/identity.mjs` 的 `binaryPath(profile)` 发现目标不存在就直接报错，
   并告诉你该跑哪条 `cargo build`；它**不会**回落到另一个 profile。
2. **旧名字产物会被判红**：`node parity/check-identity.mjs` 会扫 `target/debug`、`target/release`，
   发现 `od-server(.exe)` 就失败——那是改名前的构建，留在盘上只会制造「我启动的是哪个」。
3. **进程是旧的，不等于代码是旧的**：改了代码必须重新构建并**重启进程**；
   桌面版/浏览器里看到旧行为时，先确认进程启动时间晚于构建时间（这个坑在 2026-12-03 已经踩过一次，
   见 `docs/Taolun.md` 关于 `/deployments` 501 的那条）。

常用命令：

```powershell
cargo build -p od-server                 # 开发用 debug 产物
cargo build -p od-server --release       # 性能脚本与发布用 release 产物
.\target\debug\odr.exe                   # 无参：起服务并开浏览器
.\target\debug\odr.exe --port 7456 --data data   # 指定端口/数据目录（不弹浏览器）
.\target\debug\odr-prompt.exe --help     # 提示词装配 CLI（不是服务端）
```

**两个 exe 各管什么**：

| 二进制 | 职责 | 敲错会怎样 |
| --- | --- | --- |
| `odr` | 本地服务：网页 + HTTP API + `odr mcp`（stdio） | — |
| `odr-prompt` | 提示词装配 CLI（`profiles` / `assemble-prompt` / `run`…），不提供网页与 API | 无参调用会打印用法，并提示「要启动服务请用 `odr`」 |

`--static` 与 `--data` 这类路径参数是**仓库根相对**的：服务端会从可执行文件往上找
`project.config.toml` 定出应用根，所以**在 `target/debug` 里直接跑 `odr.exe` 也能找到
`web-vite/dist` 与 `data/`**，不会出现「静态产物不存在、只有 API 可用」。安装后的布局
找不到该文件时，才回落到当前工作目录。

## 5. 改名 checklist

改任何一个名字，按这个顺序做，一步都不要跳：

1. 改 `project.config.toml` 对应字段。
2. 若改的是 `cli.bin`：同步改 `crates/od-server/Cargo.toml` 的 `[[bin]] name`（Cargo 读不了配置）。
3. 跑 `node parity/check-identity.mjs` —— 它会指出还有哪些地方没跟上。
4. 若改的是 `cli.bin` 或 `mcp.serverName`：跑 `node parity/brand-rewrite.mjs` 重写
   `zh-CN` / `en` 两个语言包里的命令示例（脚本幂等，可反复跑）。
5. 跑 `node parity/check-local-mods.mjs` —— 台账、`// od-patch: LM-xxx` 标记、实际差异三方一致。
6. 跑 `node parity/diff-vendor.mjs` —— 确认 `web-vendor` 的差异集合没有意外变化。
7. 更新本文件第 1 节的表，以及 `docs/LocalModifications.md` 里相关 LM 条目的「改动」列。

## 6. 校验命令

```powershell
node parity/check-identity.mjs          # 身份一致性（配置 ↔ Cargo ↔ Rust ↔ 前端 ↔ 脚本）
node parity/check-local-mods.mjs        # 本地化台账 ↔ 标记 ↔ 实际差异
node parity/diff-vendor.mjs             # web-vendor 与上游的差异清单
node parity/brand-rewrite.mjs           # 文案口径重写（幂等）
```

## 7. 相关台账条目

| 条目 | 内容 |
| --- | --- |
| `LM-013` | 身份单一来源层：`project.config.toml` + `parity/lib/identity.mjs` + `check-identity.mjs` + `Cargo.toml` 二进制名 + parity 脚本取路径 |
| `LM-014` | 前端 MCP 键名常量：`SettingsDialog.tsx` / `agent-guide.ts` 的硬编码改为 `__OD_MCP_SERVER_NAME__` |
| `LM-015` | 文案口径重写：`zh-CN` / `en` 的 `od` / `pnpm tools-dev` / `apps/daemon/dist/cli.js` 换成 `odr` / `cargo build` 口径，由 `parity/brand-rewrite.mjs` 可重放 |
| `LM-016` | `buildHint` 与兜底文案：服务端错误提示改为本地口径（可执行文件缺失、数据目录不可写） |

行为级偏离（MCP 服务端由 Node 进程变为 Rust 原生、工具集不含云账号两项、无工作区 scope、无 MCP 观察上报）
记在 `docs/Extensions.md` 的 `EXT-005` ~ `EXT-007`。
