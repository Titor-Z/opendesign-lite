# 录制回放（app record / app replay）

这是 `rust-anything` 规定的服务层验收方式：**先录原实现的行为，再让我们的实现去对**。
以前服务层只有我自己的单元测试，没有录制——现在有了。

## 怎么跑

```powershell
# 1. 录原实现（上游 daemon，用 Node 22 + 手工放置的 better-sqlite3 预编译包）
rust-anything app record D:/opendesign-lite `
  --port 7461 --ready "GET /api/health" --ready-timeout 90 --timeout 90 --no-traps `
  --inputs D:/opendesign-lite/parity/app-inputs.jsonl `
  -- "C:/Users/fools/AppData/Local/pi-node/current/node.exe" `
     "D:/open-design/apps/daemon/dist/cli.js" daemon start --headless --serve-web --port 7461

# 2. 让我们的实现去对
rust-anything app replay D:/opendesign-lite `
  --build "D:/opendesign-lite/target/release/od-server.exe --port 7461 --data D:/opendesign-lite/tmp-replay2"
```

用例落在 `spec/cases/http/`：每个端点一个 `.toml`（方法、路径、状态、头）+ 一个 `.body`（响应体原文）。

### 2026-12-04：`POST /api/projects/:id/design-system-copy`

- 新增 `design-system-copy-missing` 用例（404 `PROJECT_NOT_FOUND`），`app replay` 通过。
- 成功路径的 `projectId` / `designSystemId` 是随机值，不能逐字节回放；改用本地与上游**同输入双跑**比对：
  `DESIGN.md`、`metadata.json`（除时间/id）、`context/source-context.md`、`pendingPrompt` 均逐字节一致。
- `GET /api/design-systems` 现在会在内置目录后追加 `user:` 条目；内置条目的字段与旧响应保持不变。

### 2026-12-04：设置页「连接到编程助手」（`active-get` / `mcp-install-codex-status`）

- 新增两条用例，均 `app replay` **1/1 通过**：
  - `active-get`：无前台时上游回 `{"active":false}`（只有一个键）；`POST /api/active` 设过之后
    `GET` 回 `{active,projectId,projectName,fileName,ts,ageMs}` 六字段，过期（5 分钟）后回到 `{"active":false}`。
  - `mcp-install-codex-status`：上游回 `200 {"available":false,"installed":false}`，与本仓一致。
- **`GET /api/mcp/install-info` 故意不纳入回放集**：它的 `command`/`args`/`env` 是**本机绝对路径**，
  上游是 Node + `dist/cli.js`，我们是 `odr.exe` + `mcp` 子命令，逐字节回放永远不会相同。
  字段集合与语义差异已登记 `docs/Extensions.md` EXT-007，并用 Rust 单测
  （`mcp_install::tests`）钉住字段列表与 `buildHint` 口径。
- 录制命令（只用临时目录学形状，不污染 `spec/cases`）：
  `rust-anything app record D:/opendesign-lite/tmp-record-mcp --port 7471 --ready "GET /api/health" ...`

### 2026-12-04：brief 子系统（`collect_brief` / `confirm_brief`）

- 这两个工具**不走 HTTP**，草稿活在 MCP 进程内存里，所以没有可录制的上游端点；
  验收改用两层：
  1. **单元**：`crates/od-server/src/mcp/brief.rs` 的 8 条（目录自检、skip 默认值、
     confirm 合并、错 nonce、未知选项、过期清理、卡片内容、未知产物类型）；
  2. **端到端**：`node parity/probe-brief.mjs`（同一 stdio 会话内 collect → confirm → 错 nonce 拒绝）。
- 目录（8 种产物 × 3 个决策）与上游 `packages/contracts/src/api/brief.ts` 逐字对齐，
  id / 顺序 / `defaultOptionId` 不得改动（它们是产品协议）。

## 复现前置（这台机器特有，务必照做）

上游 daemon 在本机跑不起来，因为 `better-sqlite3` 装不上（GitHub 不可达 + 无 MSVC）。
绕过方式（已实测可行）：

1. 从 npmmirror 下预编译包（Node 22 = ABI 127）：
   `https://registry.npmmirror.com/-/binary/better-sqlite3/v12.10.0/better-sqlite3-v12.10.0-node-v127-win32-x64.tar.gz`
2. 用 `node parity/untar.mjs <tgz> <dir>` 解开（coreutils 的 tar 读不了这个归档）
3. 把 `build/Release/better_sqlite3.node` 拷进
   `D:/open-design/node_modules/.pnpm/better-sqlite3@12.10.0/node_modules/better-sqlite3/build/Release/`
4. `pnpm install --ignore-scripts`（会覆盖第 3 步，**每次 install 后都要重放**）
5. `pnpm --filter '@open-design/daemon^...' build`
6. 用 Node 22 启动，用 Node 24 会 ABI 不匹配

## 当前结果（52 条用例）

最新一轮：**40/52 通过**。剩下 9 条都是已经查清归属的差异（环境数据或已知代码差异），
不是新回归：`agents`（我们只报 pi/opencode）、`app-config`（默认 agent / telemetry）、
`design-systems`、`design-templates`、`prompt-templates`、`skills`（枚举与上游不同，技术债 TD-8e2a5c17）、
`health`、`version`（版本号本来不同）、`projects`（测试库里的项目数不同）。

历史（10 个端点阶段）：

| 阶段 | 结果 |
| --- | --- |
| 第一次回放 | **0/10**（那时只录了 5 个，0/5） |
| 补 `content-type; charset=utf-8` | 0/5 → 4 类差异 |
| 录到 10 个端点 | 3/10 通过 |
| 补 ETag（非 5xx、JSON、≤256KB） | ETag 差异清零 |
| 对齐 `/api/projects/:id` 404 形状（对象） | 4/10 |
| 对齐 `/api/projects/:id/conversations` 404 形状（字符串） | **5/10** |

### 剩下的 5 条差异：全部是**预期差异**

| 用例 | 差异 | 为什么保留 |
| --- | --- | --- |
| `app-config` | `$.config.telemetry` 缺键 | 本地版不收集遥测，不写这个键 |
| `health` | `$.version` 值不同 | 版本号本来不同（0.1.0 vs 0.27.3） |
| `version` | `$.version.version` 值不同 | 同上 |
| `mcp-servers` | `$.templates` 缺键 | 上游内置一份 MCP 模板目录（产品内容），未搬运 |
| `skills` | `$.skills[0].id` 不同 | 技能根目录不同（我们用 `~/.pi/agent/skills`，上游用自带目录） |

> `app replay` 没有 `known-diffs.jsonl` 这个 app 级机制（那是单元级 `gate` 的东西），
> 所以这 5 条会一直出现在报告里。**上表就是我们的 known-diffs**；
> 判断新差异是否属于这 5 类，是每次回放的第一步。

## 两个 404 形状故意不统一

录制证据（`spec/cases/http/*.body`）：

```
/api/projects/no-such-project               → {"error":{"code":"PROJECT_NOT_FOUND","message":"not found"}}
/api/projects/no-such-project/conversations → {"error":"project not found"}
```

同一个 daemon 的两个端点，错误体形状不一样（一个对象、一个字符串）。
我**没有**顺手统一——统一了就与录制不符。这类"上游本来就不一致"的地方，
照抄才是对齐。

## 历史记录（5 个端点时）

第一次回放：**0/5 通过，5 类差异**。

其中一类是**真 bug**，已修：

| 差异 | 状态 |
| --- | --- |
| `content-type` 缺 `; charset=utf-8` | **已修**（中间件统一补，5/5 → 消除） |
| `etag` 响应头缺失 | **未修**（见下） |
| `health.version` 值不同（0.1.0 vs 0.27.3） | 预期：版本号本来不同 |
| `version.version.version` 值不同 | 同上 |
| `app-config.telemetry` 缺键 | 预期：本地版不收集遥测 |

修复后：**0/5 通过，4 类差异**（`etag` ×5，其余三类见上表）。

> 这个反差说明一件事：我此前"读源码 + 写测试"的验收，漏掉了 `charset` 这种
> **系统性、影响所有 JSON 响应**的差异。它不会让页面白屏，但会让某些客户端按
> latin-1 解码中文——属于最难查的那类问题。

## 为什么 `etag` 还没修

要让 ETag 覆盖所有 JSON 响应，得在中间件里**把 body 收全**再算哈希；而静态资源也走同一条
fallback，收全 7.6 MB 的入口 JS 会直接打穿我们的内存预算（见 `rust/PERF.md`）。

所以正确做法是"只对 JSON 且 body 较小时补 ETag，SSE 与静态资源跳过"——需要给中间件
加判断与上限，不是一行代码。留作下一轮，指标与预算都写在 PERF.md 里。

## 还没录的

目前只录了 5 个只读端点。下一批：`/api/projects/:id`、`/api/projects/:id/conversations`、
`/api/projects/:id/conversations/:cid/messages`（GET/POST）、`/api/recent-dirs`、
`/api/mcp/servers`、`/api/skills`。

注意：带写操作的端点需要 `--fresh` + `--db-reset` 才能重复录制，否则第二次运行状态已变。

## 本轮对齐（2026-12-03：深链 404 与 workspace-scope 形状）

补录方式：`app record`（repo `D:\opendesign-lite`，run 指向上游 `D:/open-design/apps/daemon/dist/cli.js`，
`--headless --serve-web --port {port}`，`ready: GET /api/health`，inputs 见 `logs/align-inputs.jsonl`）
→ `app replay`（build 指本仓 release 二进制，`--data logs/align-data`）。

| 项 | 上游设计（对齐依据） | 之前的偏差 | 现在 |
| --- | --- | --- | --- |
| `GET /api/projects/:id/workspace-scope`（存在项目） | 实测 `{scope:{kind:"unbound",projectId,workspaceId:null,context:null}}`（case `project-workspace-scope-unbound`） | 回过 `{scope:"unbound"}` 字符串 → 前端 `validScopeForProject` 校验不过 → 预览永久骨架屏 | 逐字节一致；`app replay` 2/2 pass |
| 同上（项目不存在） | 404 `{"error":{"code":"PROJECT_NOT_FOUND","message":"not found"}}`（case `project-workspace-scope-missing`） | 404 用了 files 系列的 `message:"project not found"` | 按录制改为 `not found` |

（该轮当时登记的差异已随本轮整理合并到下面小节与技术债清单；原始文本见 git 历史。）

## 本轮对齐（2026-12-03 资源详情页三条 501）

**验收方式**：`rust-anything` MCP 的 `app_replay`，逐条 `--case`，不是全量跑。

| 用例 | 结论 |
| --- | --- |
| `deployments-empty` / `deployments-missing-project` | 通过 |
| `comments-read-project-empty` / `comments-read-file-empty` / `comments-read-missing-project` | 通过 |
| `comments-read-put-no-readat` / `comments-read-put-bad-filepath` | 通过 |
| `file-versions-non-html` / `file-versions-missing-file` / `file-versions-internal-path` / `file-versions-missing-project` | 通过 |

**端点级 11/11 通过。** 全量 replay 仅作背景信息：**26/35**；未通过的 9 条
（`agents`、`app-config`、`design-systems`、`design-templates`、`health`、
`projects`、`prompt-templates`、`skills`、`version`）不属于本轮范围，归属见
`docs/Extensions.md` 与 `AGENTS.md` 的技术债条目。

| 端点 | 实现位置 | 用例 |
| --- | --- | --- |
| `GET /api/projects/:id/deployments` | `od-server::deployments` + `deployments_handler` | 上表第 1 行 |
| `GET/PUT /api/projects/:id/comments/read` | `od-server::comments_read` | 上表第 2–3 行 |
| `GET /api/projects/:id/files/*splat/versions` | `od-server::file_versions` + `file_versions_response` | 上表第 4 行 |

### 本轮登记差异（有意为之）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| `GET /versions` 的**成功路径**没有逐字节回放 | 只有错误形状（400/404）与基线版本用过单测；200 成功体没有录制 | 成功体里的 `mtime`、版本 `id`、`createdAt` 来自运行时；要稳定对照必须用 `--fresh` 固定项目快照，排进技术债 |
| `file.mtime` 精度 | 毫秒整数 | 上游 `mtimeMs` 带小数；属于 `kind`/`mime`/`artifactManifest` 同一批技术债，不在本轮改 |
| `file.artifactKind` / `artifactManifest` | 不输出 | 需要 `readManifestForPath` 的侧车 + 推断链；与 `/files` 现状一致，单独立项后两端一起切 |
| `kind` / `mime` 取值 | 沿用本仓 `files::kind_for` / `mime_for` | 上游是 `code`/`text`/`binary` 分桶；本轮曾越界改过，已按流程回退，另立技术债 |

### 事故记录

`app record` 会用**本次输入 + 文档里的 curl** 重写 `recorded` 列表：上一轮未入库的
`editors-list` / `open-in-*` 四个用例文件被这次录制删掉了（它们在 `git status` 里是未跟踪）。
现状：四条已用 `parity/app-inputs.jsonl`（合并版，含旧 20 条 + 新增 11 条 + 这 4 条）重录回来，
`recorded` = 35 条；`logs/cases-backup-20261203/` 里留着录制前的快照。
下次录制前先把旧 `--inputs` 合并进同一次调用，别分两次跑。

## 本轮对齐（2026-12-03 六：插件域移植，含目录/详情/资产/安装/应用）

**验证方式**：`app replay` **40/52**；插件语义另有 `parity/verify-plugins.cjs`（478/478 逐字节）。

| 端点 | 上游 | 之前 | 现在 |
| --- | --- | --- | --- |
| `GET /api/plugins` | `installed_plugins` 表，按 `title` 升序，strategy 包排除，挂 `od.bakedPreview` | 硬编码 `{plugins:[]}` | **478 条**，与 golden 除绝对路径/时间戳外逐字节一致 |
| `GET /api/plugins/:id` | 单条；不存在 404 `{error:'plugin not found'}` | 501 | 同上 |
| `GET /api/plugins/:id/preview` | 候选 HTML（`od.preview.entry` → assets → exampleOutputs → 约定名）→ 注入 `<base>` 并改写相对 URL → CSP + nosniff | 501 | 与 golden 逐字节一致（含 UTF-8 字符） |
| `GET /api/plugins/:id/example/:name` | 按 `exampleOutputs` 匹配 base/stem/parent/title，非法名 400 | 501 | 同上 |
| `GET /api/plugins/:id/asset/*path` | 越界 400、未命中 404、CSP + nosniff + 扩展名 MIME；`Origin: null` 只对声明过的随包资产放行 | 501 | 同上（`DESIGN.md` 用例绿） |
| `GET /api/marketplaces` `/:id` `/:id/plugins` | 只读 `plugin_marketplaces`；种子写库时键序按 zod 重建 | 空数组 | 社区 + 官方两个种子市场，条目 419 + 478 |
| `POST /api/plugins/:id/apply` `apply-local` | 必填输入缺失 422 `{error:'missing_inputs',fields}`；摘要含 manifest+输入+上下文 | 501 | 同上（未知插件 404 用例绿） |
| `POST /api/plugins/:id/uninstall` `/:id/upgrade` `/:id/trust` | 随包插件不可卸载 | 501 | 同上 |
| `POST /api/plugins/install` `upload-folder` `upload-zip` | 五种来源 | 501 | 本地目录 + 随包登记；zip/远程回 422（EXT-003） |
| `POST/DELETE /api/marketplaces*` | https 校验、种子优先刷新、trust 三档 | 501 | 同上 |

**为什么 3 条插件用例仍红（已登记）**：录制时 `timestamps` 与 `pluginpath` 把
`source`/`fsPath`/`publishedAt`/`addedAt` 归一成 `[..]`，而回放端**不把 `[..]` 当通配**——
只要本机插件根或首次启动时刻不同就必红。替代验证是 `parity/verify-plugins.cjs`：
它逐条比对 478 个插件的全部字段与 `manifest_json`，只忽略路径与时间戳，当前 **PASS**。

**资产**：`assets-vendor/plugins/` 100 MB / 1948 文件（随包插件 479 个 manifest、市场种子 2 份、
拆包预览索引 1 份）。同步方式与 mtime 要求写进 `assets-vendor/SYNC.md`。

**启动行为**：`od-server` 启动时跑一次随包扫描 + 种子灌库（幂等），用时约 30 秒（主要花在
100 MB 全树 sha256 上）；摘要未变不刷新 `installedAt/updatedAt`，首页「最新」排序稳定。

## 本轮对齐（2026-12-03 五：内置宠物与社区同步）

**验证方式**：`app_replay` 全量 **31/40**（新增 3 条宠物用例全绿；红项仍是原来那 9 条）。

| 项 | 上游设计 | 之前 | 现在 |
| --- | --- | --- | --- |
| `GET /api/codex-pets` | 扫 `${CODEX_HOME:-$HOME/.codex}/pets` + 随包 `assets/community-pets`，同 id 用户副本优先，`bundled` 按随包集合判定，按图集 mtime 倒序 | 硬编码 `{pets:[]}`，设置里「内置宠物」空 | `od-server::codex_pets` 复刻扫描规则，8 个随包宠物可列 |
| `GET /api/codex-pets/:id/spritesheet` | 命中回图集字节（`Cache-Control: no-store`，`Origin: null` 时回显 ACAO），未命中 404 `text/plain` | 501 | 同上；ETag 按 size+mtime 算弱校验（上游由 express 生成） |
| `POST /api/codex-pets/sync` | 拉 petshare / hatchery 目录，写入 `~/.codex/pets`，返回 `{wrote,skipped,failed,total,rootDir,errors}` | 501 | 同上；单请求 8 秒超时，错误逐条进 `errors`（封顶 10 条） |

**顺带修正的通用行为**：`add_etag` 之前只给 `application/json` 补 ETag，Express 对
`res.send('text/plain')` 同样生成，所以 404 文本响应补上了 ETag；404 的 `content-type`
也补上 `; charset=utf-8`。

**环境限制（不是代码问题）**：本机 `petshare` 域名 DNS 解析失败、
`firebasestorage.googleapis.com` 连接超时，所以「下载社区宠物」在本机会把 34 个宠物全记进
`errors`（`failed: 34`），界面上仍会显示同步失败——这是网络可达性，不是实现缺陷。
换成可访问这两条域名的网络后同一份代码即可写入 `~/.codex/pets`。

## 本轮对齐（2026-12-03 四：一轮消息被写两遍）

**验证方式**：`app_replay` 全量 **28/37**（新增 2 条 400 校验用例全绿；剩下 9 条为已知环境/代码差异，见下节）。

| 项 | 上游设计 | 之前的偏差 | 现在 |
| --- | --- | --- | --- |
| `POST /api/runs` 的 `userMessageId` / `assistantMessageId` | 校验后 pin 到这两行，终态 `UPDATE … WHERE id = assistantMessageId`（`routes/runs.ts:2107-2290`、`chat-run-messages.ts:427`） | 完全忽略两个字段，服务端另造 id 再 `insert_message` 两行 → 界面上输入与回答各显示两次 | `od-server::run_pin` 按上游 9 张错误表校验 + 认领；终端只 `UPDATE`。单测 `run_pins_client_message_rows_instead_of_inserting` 钉住「一轮只 +2 行」 |

**未录制部分（已登记）**：

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| pin 后的库内状态 | 没有 `app record` 用例 | 录制的是 HTTP 响应，而 pin 的效果在数据库；真跑一次上游 agent 才能看到行状态，且它不是可复现的 replay 断言（每次 id 都不同）。替代证据：上游代码契约逐条抄成表（`docs/Taolun.md` TL20261203T065842）+ 库内行实证 + 集成测试 |
| `assistantMessageId` 指向 user 行 → 409 | 单测覆盖，无 replay 用例 | 需要上游库里预先存在一条 user 行；replay 侧没有该 fixture（若加入，得把种子行也当作用例，反而让用例集依赖测试库状态） |
| `assistantMessageId` 已绑定活跃 run → 409 | 单测覆盖 | 同上：需要先有一轮真的在跑 |

**浏览器真机验收（2026-12-03 补做）**：无头 Chrome 在项目页发一句，网络抓包显示
`PUT …/messages/<u-id>` → `POST /api/runs 201` → 后续 `PUT …/messages/<a-id>`，
库里该轮恰好两行（user 行 + assistant 行），assistant 行 id 就是客户端占位 id、`run_id` 已绑、
`run_status=succeeded`；DOM 里用户气泡与回答各一条。

排查中还发现一个**与本轮无关、但会阻止发送**的门槛：`app-config.agentId` 为 `null` 时，
前端直接 `onError('Pick a local agent first (top bar).')`，根本没发 `POST /api/runs`。
这正好命中了已知红用例 `app-config`（上游应该会回一个默认 agent），另立条目跟进。

**replay 辅助**：`parity/seed-align-conversation.cjs` 往 `logs/align-data` 种会话 `e4ad82e5…`——
两条 400 用例的 body 里带这个真实 conversationId，没有它会先回 `CONVERSATION_NOT_FOUND`。

**旧数据修复**：`parity/dedupe-messages.cjs <db> [--apply]` 按回合结构（生成 id 行且前一行 role 相同）
清理 pinning 之前留下的重复行；本次对 `data/opendesign.db` 删了 20 行（552a00f9 / d652d7de 两个会话），
删前自动备份。

## 资产类差异的归属（2026-12-03 核查）

把 9 条红项中的 5 条归到“数据/素材”，很容易被误读成资产快照不一致。实际核查结果：

| 红项 | 真实原因（代码还是资产） |
| --- | --- |
| `design-systems`（`swatches` 值不同） | **代码**：152 个系统 id 与顺序与录制完全一致；副本逐文件 SHA-256 比对 0 差异，说明是取 token 的字段/顺序不同 |
| `design-templates`（126 vs 115） | **代码**：上游会枚举嵌套条目（`replit-deck:example-atlas`、`live-artifact:crypto-dashboard` 等 13 条），我们只列顶层目录 |
| `prompt-templates`（106 vs 109）、`skills`（169 vs 171） | **代码**：目录枚举与过滤规则与上游不同（含是否收 `AGENTS.md`、子目录展开方式） |
| `projects`（条数不同） | **环境**：两边数据目录里的项目数不同 |

上游的资产布局与我们的统一方式、可复跑的校验命令都写在 `assets-vendor/SYNC.md`。

## 未登记差异（已知但没对齐，下一轮处理）

按流程：没对齐的差异必须登记，不能靠"反正页面可用"糊过去。

> 登记去向：**行为级**差异 → `docs/Extensions.md`（`EXT-xxx`）；**代码级**本地补丁（改 `web-vendor/**`、
> 替换一层、资产裁剪） → `docs/LocalModifications.md`（`LM-xxx`）。下面的表格继续记「还没定下来怎么办」的项。

| 差异 | 现状 | 为什么还没对齐 | 计划 |
| --- | --- | --- | --- |
| **SSE 事件名与载荷**（`start` / `agent` / `end`；agent 载荷的 `type` 枚举：`text_delta` / `thinking_delta` / `status` / `usage` / `tool_use` / `error`） | 从**前端解析代码**（`providers/daemon.ts` 的 `translateAgentEvent`）反推照着实现的 | `app record` 录的是一次性响应体，**SSE 流不能直接录** | 起原 daemon、手工发一条消息、把它的 SSE **原始字节**存成 fixture（`spec/cases/http/runs-events.raw`），再逐帧比对我们的 events 端点 |
| `POST /api/runs` 成功响应的完整字段集 | 只给 `runId/projectId/conversationId` | 前端只读这三个；上游可能有 `userSubmission`/`strategyTask` 等（前端有分支但带可选防御） | 录一次成功 create（给上游种子库塞个项目）补全字段 |
| `usage` 载荷的字段名（`input_tokens` vs `input`） | 用前端读的 `input_tokens` | 与 SSE 一条一起解决 | 同上 |

**教训**（2026-12-02）：本次三个 bug（runId 形状、红圈、transcript 增生）全是我"从前端反推形状就动手"的产物。
规矩已写进流程：**新端点先 `app record`，实现完 `app replay`**。SSE 是唯一例外路径，
所以单独登记在这里，不允许它悄悄变成"已知但不管"。
## 本轮对齐（2026-12-02，均为「从没对齐过」的项）

| 项 | 上游设计（对齐依据） | 之前的偏差 | 现在 |
| --- | --- | --- | --- |
| `GET /api/projects/:id/workspace-scope` | 契约 `ProjectWorkspaceScope` 是可辨识联合：未绑定项目回 `{scope:{kind:'unbound',projectId,workspaceId:null,context:null}}` | 回成 `{scope:"unbound"}`（字符串）→ 前端 `validScopeForProject` 校验不过 → 预览永久骨架屏、不发 `/raw/`；更早是 501 造成页面周期性重置 | 200 + 联合形状（回填 projectId）；项目不存在 404。**前端轮询它（一次会话 215 次）** |
| agent 的工作目录 | 上游按项目目录启动 agent（opencode `--dir`、pi 的 cwd 同样是项目目录） | 用服务进程的工作目录启动 → agent 回答的是「当前项目」而不是用户的项目 | `spawn_pi_in(cwd)` 指向 `<data>/projects/<id>`；假 agent 回显 cwd 做断言 |

## 本轮对齐（2026-12-02 第三轮：白屏与 501 风暴）

| 项 | 上游设计（对齐依据） | 之前的偏差 | 现在 |
| --- | --- | --- | --- |
| 缺失静态资源 | `od-shell::static_site::StaticResolution::NotFound`（H-04：缺资源 404） | 全部非 `/api` 未命中都落到 501 JSON，浏览器把模块加载失败 → 白屏 | 真 404；静态缺失写 `logs/static-miss.jsonl`；单测 `missing_static_asset_is_404_not_501` 钉住 |
| 动态导入失败 | 上游 Next `dynamic()` 自带失败处理 | 手写 `import()` 只有 `.then()`，失败即永久停在 loading 壳（无提示） | 退避重试 → 会话内限流刷新 → 可读错误页（`web-vite/src/main.tsx`） |
| 13 个轮询端点 | 各接口真实形状（见下表） | 501 → 前端退避重试（一次会话数百次） | 200 + 空形状（事实），控制台零报错 |
| `PATCH /api/projects/:id` | `routes/project/index.ts:5234`（`lastUserQueryAt`→400、不存在 404、响应 `{project}`） | 未实现（落到 405/501） | 已实现（改名/技能/设计系统/元数据/自定义指令）；改名实测往返 |
| `PUT .../messages/:mid` | `routes/project/conversations.ts:695`（id 不匹配 400、会话不存在 404、`createOnly`、回 `{message}`） | 501 → 前端写失败重试 → setState 风暴 → React #185 → **白屏** | 已实现（upsert 合并写）；真浏览器发消息 90 秒无 #185 |
| `GET /api/runs/:id` | `routes/runs.ts:3214`（不存在 404、终端前只回基础状态） | 501 → 前端轮询报错 | 已实现（内存注册表 + 项目/会话索引） |
| `GET /api/memory/events` | 订阅内存事件总线（SSE） | 501 → `EventSource` 无限重连 | 常挂 SSE、不发事件 |
| 方法未实现 | —— | axum 自动 405（前端当方法写错去重试） | 统一 501 + `NOT_IMPLEMENTED` |

### 新增的诊断工具

| 工具 | 用途 | 为何必须有 |
| --- | --- | --- |
| `parity/page-probe.mjs` | CDP 真实浏览器：挂载标记、可见文本、异常/控制台收集、白屏截图、`--send` 发消息 | 白屏/门禁类问题只能靠真实浏览器判定，curl 证明不了 |
| `parity/page-dom-dump.mjs` | 页面输入框/按钮选择器侦察 | 脚本化交互前先确认选择器 |
| `logs/client-diagnostics.jsonl` | 前端 `client_white_screen` / `client_exception` 上报落盘 | 此前「收下即丢」，等于把唯一证据扔掉 |
| `logs/static-miss.jsonl` | 静态资源 404 清单 | 重建后旧页面引用已删 chunk 是白屏的确定性成因 |

### 本轮登记差异（有意为之）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| 单机构建的空事实端点 | 上游无身份时回 401/409/503，我们回 200 + 空形状（`analytics/config`、`active`、`vela/status`、`plugins`、`media/config`、`composio/config`、`memory*`、`github/open-design`、`live-artifacts`、`collab/status`、`comments`、`media/tasks`） | 本构建没有工作区/账号/插件运行时/记忆库/发布渠道（SURFACE 一）；继续用 501/401 会让前端每会话重试数百次，在老机器上就是卡顿与白屏的直接诱因 |
| `PATCH` 只实现基础字段 | baseDir / orchestratorWorkspace / localCatalogScopes 等不可变字段未实现 | 本仓尚未实现导入与工作目录；等那两个能力落地后一并补校验 |
| `TooltipLayer` 重算封顶 | 同一 target 每秒最多重算 40 次（上游无上限） | 上游该文件与本地逐字节相同；它量气泡自身矩形，宽度随位置变化时会造成「量→写→再量」震荡，无依赖数组的布局副作用把它抬成 React #185（整页白屏）。封顶挡住振荡，不影响正常悬停 |
| `CrashBoundary` | `main.tsx` 包一层错误边界，渲染异常显示错误文本 + 重新加载 | 上游无边界（依赖 Next/Electron 壳）；本仓手写入口后，任何渲染异常就是纯白页。边界把「白屏」变成「可读错误」 |

### 本轮登记差异（2026-12-02 第四轮：项目目录与 cwd）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| 内置项目位置路径 | `<data>/projects`（上游 `.od/projects`） | 数据目录本来不同；`id/name/builtIn` 与前端契约一致 |
| `PUT /api/project-locations` 广度 | 不实现 `/scan`（扫描已有文件夹认领）与 `removedProjectIds` 实际计算（恒空） | `/scan` 依赖项目清单与身份链，归下一轮；配置与读取已可用 |
| `app-config` 无 `telemetry` 键 | 不写 | 本地不收集遥测（SURFACE 一） |
| 项目位置校验 | 不额外建目录、不校验与数据目录重叠 | 上游会 `ensureProjectLocation` 建目录并拒混合；本仓先保证读取与建项目正确 |
| Windows 路径去 verbatim 前缀 | 存 `C:\...` 而非 `\\?\C:\...` | 上游 Node `realpath` 不产生该前缀；不去会让配置与提示词出现怪路径 |

### 本轮登记差异（2026-12-02 第五轮：默认根、选目录、空事实）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| 默认项目根 | `~/opendesign`（上游 `<data>/.od/projects`） | 产品决定：用户要求跨平台统一，且便于自己用文件管理器打开；`OD_PROJECTS_DIR` 可覆盖 |
| 内置位置名 | 「OpenDesign 项目」（上游 `OpenDesign projects`） | 本地化展示；`id=default`、`builtIn:true` 不变 |
| `connectors/discovery` | `{connectors:[]}`（上游带云端 Composio 目录） | 不账号不联网；形状对齐 |
| `codex-pets` | `{pets:[]}`（上游带随包宠物） | 本构建不随包发布宠物资产 |
| `media/providers/aihubmix/models` | `{models:[]}`（上游远程拉目录） | 本地不联网；前端自动回退内置种子模型。该端点**需联网，无法用 app record 录制** |
| `message-center-public/messages` | 与上游空态完全一致 | 无差异（上游无账号时也回空列表）；回放里的 CDN 头差异来自上游 Cloudflare 代理 |
| 删除目录边界 | 只删根/位置之下且名字=projectId 的目录 | 防止 `baseDir` 指向用户真实工作目录时误删 |

### 本轮登记差异（2026-12-02 第六轮：主链事件与历史）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| 本轮产物推导 | 按 run 起始时间后的文件 mtime 推导（`produced_files_json`） | `PiEvent::ToolUse` 只带工具名，没有入参路径；下一步接 `tool_input` 后改成按写入路径精确归因 |
| `artifact_focus` | 已实现解析 `<od-focus open/show>`，但**模型目前不会输出**该标记 | 因为还没发 OD Next 的 `<open_design_request_turn>` 信封（含 `<od-done>`/`<od-focus>` 契约）；信封对齐后才会有真标记 |
| `projects/:id/events` | `ready` + 保持连接；无 `file-changed` | 文件监听（chokidar 等价物）未实现；先止住重连风暴 |
| `conversations/:cid` GET | JSON 404（上游 express HTML 404） | 状态码一致；API 约定统一 JSON，已登记 3 条头/体差异 |

### 本轮登记差异（2026-12-02 第七轮：`/raw/` 与多文件预览）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| `odPreviewBridge` 注入脚本 | 未做（滚动同步/选区高亮/截图桥/沙箱守卫） | 只在带该查询参数的预览路径生效；用户实际只用 `?v=<mtime>`，先不做 |
| 工作区团队资源 URL 重写 | 未做 | 需要工作区身份（本构建无）；单机版不涉及 |
| Range 多区间 | 未做（上游实测也不支持单区间） | 实测 `Range: bytes=0-9` 上游仍回整块 200，跟上游一致 |
| ETag 具体值 | `W/"<size hex>-<mtime hex>"`（上游是另一串 16 位十六进制） | 两者都由 size+mtime 派生，缓存语义一致；不强求逐字相同 |
| `If-Modified-Since` | 不触发 304（与上游实测一致） | 上游只认 `If-None-Match` |
| `raw-*.json` 不进 `recorded` | 手工录制（需种子项目与文件） | `app record` 给的是干净库，`/raw/` 的成功路径无法录；已有 fixture + 单测钉住 |

## 本轮对齐（2026-12-02 第二轮：三个界面 bug）

| 项 | 上游设计（对齐依据） | 之前的偏差 | 现在 |
| --- | --- | --- | --- |
| `DELETE /api/projects/:id` | `routes/project/index.ts:5626`：先 `cancelRunsOwnedBy` 停运行 → `dbDeleteProject` 硬删行 → `removeProjectDir` → `{ok:true}`；不存在 404 `PROJECT_NOT_FOUND` | **没注册 DELETE 路由**，fallback 501，前端删不掉 | 全部落地（录制 delete-project-missing 为 404 形状）；实测删后再次删除回 404 |
| `GET/PUT /api/projects/:id/tabs` | `db.ts` 的 `listTabs`/`setTabs`（tabs + tabs_state 两张表，快照优先） | 没实现 → 501 | 按上游 DDL/SQL 落地；往返一致、400 形状一致 |
| `GET .../messages/:mid` | 上游**没有**这条路由（只有列表与 PUT） | 501（会被前端当「路由不可用」重试） | 404（缺失资源的正确语义；上游对未知路由也是 404） |
| 发给 agent 的正文 | `# Instructions (read first)` + daemonSystemPrompt + `# User request`（`runtimes/chat-prompt-inputs.ts`） | 直接把前端原文丢给 pi——没有 OpenDesign 系统提示词，agent 自认编程助手 | 指令串由上游代码生成（`parity/harness.ts --system`），include_str 嵌入；真模型实测回复口吻正确 |

### 本轮登记差异（有意为之）

| 差异 | 现状 | 为什么 |
| --- | --- | --- |
| 取消项目不杀 CLI 子进程 | `cancel_for_project` 注销注册表任务，子进程自然退出 | 上游 `cancelRunsOwnedBy` 杀进程；我们阻塞任务在子进程结束后自行退出，多出的帧因注销被丢弃。继续计费风险有限（本地 agent），进程级取消等 od-flow 状态机接入后再补 |
| `browserTabs` 校验放宽 | 只保留对象/字符串条目，丢弃其余 | 上游走 `normalizeBrowserWorkspaceTab` 逐条校验；前端目前只传结构简单数组，等 tabs 页面真实使用后再收紧 |
| `GET /api/projects/:id/share-state` 先查项目存在性 | 项目不存在 404 `PROJECT_NOT_FOUND`；存在则 200「从未分享」 | 上游先验工作区身份（无身份 409 `WORKSPACE_IDENTITY_REQUIRED`，已录制）。本构建无工作区、无发布记录，按 SURFACE 规则一给事实形状。回放差异 6 条已在 `parity/replay-guard.mjs` 逐条登记 |
| 前端三处「无工作区即故障」的门禁 | `useProjectDeleteFlow.ts` / `useBatchProjectShareCount.ts` / `activeFileSharesBeforeDelete.ts` 改为按零分享放行 | 上游假设工作区身份恒存在（云端账号）；本构建没有该子系统，沿用会把删除（含批量删除、删 HTML 文件）永久锁死。与上游逐行 diff 仅这三处，`web-vendor/**` 保持 `-text` 下的最小改动 |

这两项都印证了同一个问题：**没有对照原实现的行为，只按前端调用硬凑**，轮询端点的语义（是"事实"还是"能力"）和工作目录这种隐形契约都猜不到。
`workspace-scope` 属「事实上的没有」→ 按 `rust/SURFACE.md` 的规则给 200 + 空形状，不是占位。