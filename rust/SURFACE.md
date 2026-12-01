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

三条由此推出的推论：
1. 不联云 → 一切需要账号、团队、云端存储的接口不做；
2. 单用户 → 协同、在线状态、评论中继不做；
3. 本地进程 → 部署、市场分发、遥测上报不做。

## 一、明确不做（按域）

| 上游域 | 路由数 | 不做的东西 | 为什么 | 重新考虑的条件 |
| --- | --- | --- | --- | --- |
| `/api/workspace*`、`/api/workspaces`、`/api/project-locations` | 23 | 工作区成员、共享可见性、项目认领与转移 | 单用户没有"成员"概念；上游这套是为团队目录做的 | 要做多人协作时整域重来，不是补接口 |
| `/api/connectors*`、`/api/integrations`、`/api/amr` | 22 | 第三方连接器、AMR 云账号 | 需要云端授权与账号体系 | 有云端账号体系时 |
| `/api/marketplaces`、`/api/community` | 8 | 插件/模板市场 | 分发渠道，本地版不需要 | 要做生态分发时 |
| `/api/deploy`、`/api/objects`、`/api/public-file-stops`、`/api/social-share` | 11 | 部署、对象存储、公开发布、社交分享 | 全部依赖托管服务 | 要做发布能力时 |
| `/api/routines*`、`/api/automation-*` | 20 | 定时任务与自动化流水线 | 本地单机没有"无人值守"场景 | 要做后台自动化时 |
| `/api/memory` | 21 | 跨会话记忆库 | 依赖云端向量存储；本地意义有限 | 要做本地记忆时（可自己实现，不必对齐） |
| `/api/media`、`/api/upload`、`/api/asset-cache` | 9 | 媒体任务队列与云上传 | 已记入 `rust/OUT-OF-SCOPE.md` 的媒体管线 | 同 OUT-OF-SCOPE |
| `/api/xai`、`/api/proxy`、`/api/provider` | 12 | 出站代理与厂商直连 | 与"零 Node、本地直连 agent CLI"的定位冲突 | 需要浏览器端直连上游 API 时 |
| `/api/analytics`、`/api/metrics`、`/api/observability`、`/api/attribution`、`/api/diagnostics` | 13 | 遥测与指标上报 | 本地版不收集用户数据 | 需要产品分析时（要重新做隐私评估） |
| `/api/codex-pets`、`/api/orbit`、`/api/atoms`、`/api/research`、`/api/dialog`、`/api/editors`、`/api/test`、`/api/system`、`/api/daemon` | 24 | 实验性/内部/诊断端点 | 与产品能力无关或仅上游开发使用 | 逐条评估，不批量恢复 |
| `/api/plugins`、`/api/applied-plugins` | 27 | 插件运行时与商店 | 插件需要沙箱与分发，超出单机范围 | 要做插件生态时 |

## 二、要做（只是还没做完）

| 上游域 | 路由数 | 说明 |
| --- | --- | --- |
| `/api/projects`（读） | 35 | 项目列表/详情/会话/消息已通；文件树、产物、搜索、导出待做 |
| `/api/projects`（写） | 72 | 创建/删除/改名/文件写入等，按页面需要逐个补 |
| `/api/runs`、`/api/chat`、`/api/run-notices` | 18 | 运行生命周期、发消息、SSE |
| `/api/templates`、`/api/prompt-templates`、`/api/design-templates` | 8 | 模板目录 |
| `/api/skills` | 9 | 技能清单（`od-assets` 已有资产层） |
| `/api/mcp` | 10 | MCP 服务端连接（本地进程，符合定位） |
| `/api/tools` | 11 | 工具注册表 |
| `/api/whats-new`、`/api/recent-dirs`、`/api/app-config`、`/api/version`、`/api/health`、`/api/ready` | 9 | 启动期必需（version/health 已完成） |
| `/api/artifacts`、`/api/live-artifacts`、`/api/critique` | 10 | 产物、评审（`od-jury` 逻辑已就绪） |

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

1. **事实上的"没有"** → 200 + 空形状（例：没有工作区、没有连接器、没有市场目录）。
2. **该有但还没实现** → 501，并写进上表。
3. **本构建永远不该有**（远程目录、发布渠道）→ 501，并注明"不做"。
4. **形状没核实** → 一律不动。编出来的空形状会以"筛不出东西""下拉是空的"这种静默方式坏掉。

## 八、和验收矩阵的关系

`rust/ACCEPTANCE.md` 的 S-01 不再以「418 条覆盖多少」计价——分母本身是错的。
计价单位改为**页面**：一个页面所需的调用全部可用，才算该页完成（见 `rust/CALLED.md`）。
