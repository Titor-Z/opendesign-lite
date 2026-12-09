# 不做的接口与能力（SURFACE）

这张表回答一个问题：**上游 418 条路由里，哪些我们明确不做，为什么，什么时候该重新考虑。**

没有这张表，每遇到一个 501 都要重新犹豫一次"该不该补"——这是前几轮效率低的直接原因。


## 0. 更正：设计系统与模板**是核心，必须保留**

初版这张表把 `design-systems` / `templates` / `craft` 归进「不做」，是错的，而且自相矛盾——
`GET /api/templates` **已经实现并在页面旅程里跑通**。

重新核实后的结论：

| 域 | 路由数 | 真实性质 | 结论 |
| --- | --- | --- | --- |
| `/api/templates`、`/api/design-templates`、`/api/prompt-templates` | 8 | 本地 sqlite 表 + 本地资产 | **保留**（templates 已实现） |
| `/api/design-systems` | 23 | 本地设计系统库：设计系统目录（DESIGN.md + tokens）、预览、展示、文件读取；另有需要模型的生成/修订任务 | **保留**。读取面先做，生成任务后做 |
| `/api/craft` | 2 | craft 规范；提示词资产已在 `od-core` 一对一移植 | **保留**（HTTP 面待接） |
| `/api/library` | 15 | 本地素材/作品库（待核实是否为纯本地） | **保留**，待核实存储 |
| `/api/brands` | 10 | 品牌提取流水线（需要模型，但机制本地） | **保留**，排在设计系统之后 |

这条更正的意义：**「依赖模型」不等于「依赖云端」**。设计系统的读取、预览、文件列表全是本地
文件操作；生成任务才需要模型。把整域砍掉等于砍掉产品的一半。

## 前提

产品定位：**单机、单用户、本地**的设计工具，运行时零 Node，用 Tauri 包 WebView。

三条推论（2026-12-03 修订）：
1. 不依赖账号 → 需要云端账号/团队空间的接口不做（工作区只做本地等价物）；
2. 单用户 → 协同编辑、在线状态、评论中继不做；
3. 本地进程 → 部署发布与遥测上报不做。

**注意两处旧结论作废**：「市场分发不做」「记忆库不做」——市场改为本地目录 + 允许联网，
记忆改为本地存储 + 本地/模型抽取（见第二节）。

## 一、明确不做（只剩「发布链路」）

2026-12-03 改判：工作区/协作、媒体、记忆、市场**要做**（见第二节）。
只有真正依赖托管服务的发布链路仍不做。

| 上游域 | 路由数 | 不做的东西 | 为什么 |
| --- | --- | --- | --- |
| `/api/deploy`（写）、`/api/objects`、`/api/public-file-stops`、`/api/social-share` | 11 | 真发布到 Vercel / Cloudflare Pages、对象存储、公开发布、社交分享 | 需要托管账号与第三方 API；本产品不做分发链路 |
| `/api/analytics`、`/api/metrics`、`/api/observability`、`/api/attribution` | 13 | 遥测与指标上报 | 本地版不收集用户数据（`/api/app-config` 不写 `telemetry` 键） |

**已实现的例外（不属「不做」）**：`GET /api/projects/:id/deployments` 只读本地 `deployments` 表，
不碰 provider，2026-12-03 已实现并通过 `app replay`。

## 二、要做（四个域已改判，按优先级排列）

优先级草案：**工作区/协作 → 媒体 → 记忆 → 市场**。

### 2.1 工作区 / 协作 / 项目位置（23 条）

- 目标形态：**本地单机等价物**——没有成员与云同步，但要有"项目位置、项目归属、共享状态"的本地语义。
- 先做读面：`GET /api/workspace-scope`（已实现）、`/api/workspaces`、`/api/project-locations`（已实现）。
- 再做本地写面：项目认领/转移的本地版、目录扫描认领（`/api/project-locations/scan`）。
- 不做：成员邀请、在线状态、评论中继（无多人场景）。

### 2.2 媒体（9 条 + `OUT-OF-SCOPE.md` 的管线）

- 先做本地管线：`/api/media/config`、`/api/media/tasks`、本地缩略图/转码（ffmpeg 可选）。
- 云端 AI 生成 provider（图片/视频）后置；密钥来自设置页的 provider 配置。

### 2.3 记忆（21 条）

- 本地存储：Markdown on disk + 索引/检索 + `/api/memory/events` SSE。
- 抽取分层（与上游一致）：**本地 CLI（与聊天同一个 agent）优先** → provider 直连兜底 → 环境凭据。
- 本项目扩展：把 `pi` 接进本地 CLI 抽取（上游 `canUseLocalCliForMemory` 只列 claude/codex/opencode），
  登记在 `docs/Extensions.md`。

### 2.4 市场（8 条）

- 官方目录：把上游 `plugins/registry/`（2 文件 / 0.4 MB / 478 插件）同步进 `assets-vendor/`，离线可浏览。
- 联网：**允许**。第三方市场 `POST /api/marketplaces`（仅 `https://`）+
  `POST /:id/refresh` 拉远端 `open-design-marketplace.json`；官方目录也可从远端刷新。
- 读面：`GET /api/marketplaces`、`/:id`、`/:id/plugins` 走本地 sqlite 缓存。

### 2.5 其余「只是还没做完」的域

| 上游域 | 路由数 | 说明 |
| --- | --- | --- |
| `/api/projects`（读/写） | 35 / 72 | 文件树、产物、搜索、导出与写接口按页面需要逐个补 |
| `/api/runs`、`/api/chat`、`/api/run-notices` | 18 | 运行生命周期、发消息、SSE |
| `/api/templates`、`/api/prompt-templates`、`/api/design-templates` | 8 | 模板目录（嵌套条目枚举待修） |
| `/api/skills` | 9 | 技能清单（过滤规则待对齐） |
| `/api/mcp` | 10 | MCP 服务端连接（本地进程）。**已实现**：`install-info`、`install/codex/status`（回「不可用」事实）、stdio MCP 服务端 18 个工具 + `od://` 资源；`install/codex` 的 POST/DELETE 不做（EXT-007）；brief 两工具二期（EXT-006） |
| `/api/artifacts`、`/api/live-artifacts`、`/api/critique` | 10 | 产物、评审（`od-jury` 已就绪） |

## 三、当前回答方式

不做的域返回 **501 + `NOT_IMPLEMENTED`**，并写入 `logs/missing-calls.jsonl`。
这是刻意的：空数组会被前端读成"没有数据"，501 会被读成"没实现"。


## 五、501 还是「空事实」——一条待你拍板的规则

实测（`logs/missing-calls.jsonl` + 现场探测）暴露了一个问题：

| 端点 | 日志命中次数 | 现在的回答 |
| --- | --- | --- |
| `GET /api/workspace/directory` | **124** | 501 |
| `GET /api/integrations/vela` | **47** | 501 |
| `GET /api/connectors` | 13 | 501 |
| `POST /api/observability/event` | 12 | 501 |

124 次不是用户点了 124 次——是**前端在重试**。501 对它来说像"临时故障"，
于是退避重试，一直重试。这会持续吃 CPU 与日志，在老笔记本上是实打实的开销。

所以需要区分两种"没有"：

| 情况 | 正确回答 | 例 |
| --- | --- | --- |
| **本构建里确实没有这个能力**（事实） | 200 + 空/关闭形状 | 单机构建没有工作区 → `{items: []}` |
| **该有但还没实现** | 501 | 文件树接口 |

现在的问题是我把所有不做的域都按第二类回答了，于是第一类被当成故障在重试。

**需要你拍板**：下面这些域，允许按"空事实"（200 + 空形状）回答吗？
- `workspace/directory`、`connectors*`、`integrations/vela`、`marketplaces`
- `memory*`、`media*`、`analytics/config`、`observability/event`

同意的话我按一张逐端点的对照表实现（形状必须先查上游，不能自己编），
并把 SURFACE 里的状态从"不做（501）"改成"不做（200 空事实）"。


## 六、「501 欠账」逐条清单（为什么还没做）

这一节是给下一个动手的人看的：每条都写了**卡在哪**，避免重复调研。

| 端点 | 命中 | 卡点 | 估计工作量 |
| --- | --- | --- | --- |
| `GET /api/skills` | 4 | 需要移植 `skills.listSkills`：YAML frontmatter 解析（含 `od.mode`/`surface`/`platform`/`scenario`/`category`/`craft.requires`/`example_prompt_i18n`）+ **四个归一化推断函数** + 多根目录优先级（user 覆盖 built-in）。少任一项，前端筛选会静默失效 | 1 轮（约 200 行 + 用本机 3 个真实 SKILL.md 做样本） |
| `GET /api/agents` | 1 | 上游返回 `RuntimeAgentDef` 全量（models / reasoningOptions / fallbackModels…），字段多且被设置页直接消费；只给 `id/name/available` 会让模型下拉空白 | 1 轮（需先读 defs 的序列化形状） |
| `GET /api/runs` | 2 | 运行列表来自独立 run 存储，核心 DDL 里没有 runs 表 | 1 轮（含建表） |
| `GET /api/memory/events` | 7 | SSE 长连接。本地无事件时应保持挂起（上游是订阅内存总线）还是立刻关闭，要先定语义 | 半天（含语义决策） |
| `GET /api/media/providers/aihubmix/models` | 7 | 上游是**远程拉取**公开目录（AIHubMix 官方源）。本地版不发外部请求，返回空目录等于谎报「目录是空的」 | **不做**，保持 501 |
| `GET /api/github/open-design` | 3 | 更新检查，本地版无发布渠道 | **不做**，保持 501 |
| `GET /api/design-systems` | 7 | 上游注册方式未定位到（不在 `routes/design-systems.ts` 的 `app.get` 直注册里），需要再查 | 待查 |

## 七、判断规则（避免反复纠结）

已在用的判定实例（按本规则处理，不再单独讨论）：

| 端点 | 判定 | 依据 |
| --- | --- | --- |
| `GET /api/workspace/directory` | 200 + `{items:[], activeWorkspaceId:null}` | 规则 1：单机构建没有工作区 |
| `GET /api/projects/:id/workspace-scope` | 200 + `{scope:"unbound"}` | 规则 1：项目本就未绑定工作区 |
| `GET /api/projects/:id/share-state` | 200 + 从未分享形状 | 规则 1：无发布渠道，就没有分享记录 |
| `GET /api/analytics/config` | 200 + `{enabled:false, key:null, host:null}` | 规则 1：不接分析服务 |
| `GET /api/integrations/vela/status` | 200 + `{loggedIn:false}` | 规则 1：无账号体系 |
| `GET /api/plugins`、`/api/media/config`、`/api/connectors/composio/config` | 200 + 空目录 | 规则 1/3：插件运行时与媒体管线不做 |
| `GET /api/memory`、`/api/memory/extractions` | 200 + 空数组 | 规则 1：不做记忆库 |
| `GET /api/live-artifacts`、`.../comments`、`.../media/tasks`、`.../collab/status` | 200 + 空形状 | 规则 1：单机项目无协作/评论/媒体任务 |
| `GET/PUT /api/projects/:id/comments/read`、`GET .../files/*splat/versions` | 按上游真实实现（非 501） | 两者都是本地 sqlite / 本地文件读，与云端无关；已按上游源码移植并通过 `app replay`（见 `rust/REPLAY.md`） |
| `POST /api/active`、`GET /api/github/open-design` | 200 + 事实 | 规则 1：无在线状态/无发布渠道 |
| `GET/PUT /api/project-locations` | 200 + 内置项 + 用户配置 | 规则 1：项目位置是纯本地目录偏好，单机版必须有 |
| `POST /api/dialog/open-folder` | 200 `{path}` / 取消 `{path:null}` | 规则 1：本机对话框，Tauri 落地后由 WebView 原生能力接管 |
| `GET /api/connectors/discovery`、`/api/codex-pets`、`/api/media/providers/aihubmix/models` | 200 + 空目录 | 规则 1/3：无云端账号/不联网/不随包发布资产 |
| `POST /api/project-locations/scan` | 501（欠账） | 规则 2：该有但未实现（依赖项目清单扫描），登记为下一轮 |
| 发布/停用分享、市场、部署 | 501 | 规则 3：本构建永远不该有 |
1. **事实上的"没有"** → 200 + 空形状（例：没有工作区、没有连接器、没有市场目录）。
2. **该有但还没实现** → 501，并写进上表。
3. **本构建永远不该有**（远程目录、发布渠道）→ 501，并注明"不做"。
4. **形状没核实** → 一律不动。编出来的空形状会以"筛不出东西""下拉是空的"这种静默方式坏掉。

## 八、和验收矩阵的关系

`rust/ACCEPTANCE.md` 的 S-01 不再以「418 条覆盖多少」计价——分母本身是错的。
计价单位改为**页面**：一个页面所需的调用全部可用，才算该页完成（见 `rust/CALLED.md`）。
