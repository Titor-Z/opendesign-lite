# 对齐验收矩阵

每个关注点必须写清三件事：真值从哪里生成、比对到什么粒度、哪些逆境必须一致。
没有进入本矩阵的行为，不视为已对齐。

## 验收口径（重要）

本表里的已对齐分三种情况，不可混为一谈：

| 口径 | 含义 | 当前条目 |
| --- | --- | --- |
| golden（= record+diff） | 期望值由上游真实代码跑出来，逐条比对 | 提示词、流式过滤、解析器、评分、验收判定 |
| 单元测试 + 旅程 | 只有我们自己的测试与脚本，没有录制原实现 | 服务层全部、壳的静态资源层 |
| 手写断言 | 依据源码阅读写的断言 | 部分边界用例 |

按该工具规定，完成应等同于 gate 通过；本仓库至今没有任何单元跑过 gate（原因见 rust/DECISIONS.md ADR-012）。读表时请按上表区分证据强度。

## 真值生成方式

| 关注点 | 真值来源 | 生成命令 |
| --- | --- | --- |
| 提示词 bundle | 上游 `packages/contracts/src/prompts/` 真实代码 | `parity/harness.ts` |
| 生产轮消息 | 上游 `chat-turn-host-protocol.ts` + `od-next-production-marker.ts` | `parity/turn-harness.ts` |
| craft 规范 | 上游 `apps/daemon/src/craft.ts` 真实函数 | 待补 `parity/craft-harness.ts` |
| 验收判定 | 上游 `run-write-evidence.ts`、`question-form-detect.ts`、runtimes 判定 | 待补 `parity/verify-harness.ts` |
| 调度与控制 | 上游 `strategies/od-next/` 与 `task-store.ts` | 待补 `parity/flow-harness.ts`（状态序列回放） |
| 评审 | 上游 `critique/__fixtures__/v1/` 5 个 canonical transcript | 待补 `parity/jury-harness.ts` |

生成脚本一律先打印 `process.version`，版本写入对比记录（见 `AGENTS.md` 认知修正）。

## 1 提示词与规范资产

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| P-01 | plan 轮 bundle 整体 | 逐字节（87027 字节基线） | 已对齐 |
| P-02 | 生产轮消息整体 | 逐字节（7213 字节基线） | 已对齐 |
| P-03 | `--profile` 全部取值 | 逐字节，每 profile 一份 golden | open |
| P-04 | `--locale` / `--agent` / `--session-mode` 组合 | 逐字节 | open（`zh-CN` + `pi` 已验） |
| P-05 | 设计系统注入（DESIGN.md / USAGE.md / tokens.css / components） | 逐字节 | open |
| P-06 | craft 段落拼接顺序与缺失文件的静默跳过 | 逐字节 | **已对齐**（`parity/craft-harness.ts` → 4681 个 resolve 用例 + 10 个 sections 用例全绿） |
| P-07 | 资产嵌入后与上游文件字节相同 | 逐字节（sha256） | open |

## 2 调度与控制

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| F-01 | route / inputStage / outcome 迁移序列 | 逐字段 | open |
| F-02 | marker 结算：合法 marker 触发 plan_ready | 结论 + 可见文本 | open |
| F-03 | 逆境：无 marker / 代码块内 / key 不匹配 / 非末行 / 空计划 | 拒绝原因一致 | open（CLI 已覆盖 25 例，待接入状态机） |
| F-04 | 逆境：回复含 question-form 时不许续跑 | 布尔结论 | open |
| F-05 | 逆境：中断、失败、取消的终态 | 状态 + 结算事实 | open |
| F-06 | 冷启动续跑（native session 不可用） | 续跑消息逐字节 | open |
| F-07 | 任务版本号与并发比对（revision） | 冲突判定一致 | open |
| F-08 | 重复回合 / 重复 marker 的处理 | 结论一致 | open |
| F-09 | 流式前端：旧机器块过滤 + marker 检测 + 可见文本累积 | 逐增量 + 结论 | **已对齐**（14 段文本 × 3 种分块 = 42 个 golden 用例） |

## 3 验收

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| V-01 | 写盘证据：产物存在且非空 | 布尔 + 证据字段 | open |
| V-02 | 交付有效性 `deliverableValid` 全部分支 | 布尔 + 原因 | open |
| V-03 | 回复被截断 | 布尔 | **已对齐**（`stop_reason_is_truncation`） |
| V-04 | todo 未完成 | 布尔 | **已对齐**（清单快照与工具名判定） |
| V-05 | 结算事实集（`productionReady`、`emptyReply`、`askedUserQuestion` 等） | 逐字段 | **已对齐**（`askedUserQuestion` 由扫描链提供，`productionReady` 在 `od-flow`） |
| V-06 | 交付物路径合法性校验 | 通过/拒绝一致 | open |
| V-07 | question-form 可渲染性（JSON 语法 + 旧式子标签）与开/闭标签识别 | 逐用例布尔 / 索引 | **已对齐**（45 个 golden 用例；闭标签索引在本实现为字节偏移，已记入认知修正） |
| V-08 | 已认证 `<od-done>` 结论（含流式增量状态与事件序列） | 逐用例布尔 / 状态序列 | **已对齐**（`text_has_authenticated_done_conclusion` 系列） |
| V-09 | 交付证明（terminal + completed + deliverableValid） | 布尔 | **已对齐**（`strategy_task_proves_delivery`） |
| V-10 | 提问即否决（`turnEndedByAskingUser` 与事件序列版） | 布尔 | **已对齐**（`parity/scan-harness.ts` 覆盖围栏、行内代码、卡片内、嵌套、未闭合、标题/列表内等 14 种形态） |
| V-11 | 「带着未完成的工作结束」的优先级（截断 > 已认证完成 > 在问用户 > 最后清单快照） | 布尔序列 | **已对齐**（12 种事件序列） |
| V-12 | 写盘证据 `strategyRunWriteEvidence` | 字段 | 移交 `od-flow`（读 task store 与 run 行，不是纯函数） |

### V-10 的依赖链（下一次开工的入口）

```
turnEndedByAskingUser / eventsEndedByAskingUser / eventsEndedWithUnfinishedWork
        └─ emittedRenderableQuestionForm
              └─ scanQuestionForms               129 行（游标 + 嵌套恢复）
                    └─ chatProtocolSkipRanges     182 行（Markdown 行索引 + 跳过区间）
                          └─ splitOnOdCards        38 行
                                └─ tryParseOdCard   200 行（卡片字段校验）
```

要点：`chatProtocolSkipRanges` 用 `tryParseOdCard` 判断一段 `<od-card>` 是否合法，
不合法就当普通 Markdown。缺了它，代码块或卡片正文里的 `<question-form>` 会被误算成
“在问用户”（上游注释里的 OPEND-2364）。因此这部分必须整链移植，不得只搬上半段。

## 4 评审

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| J-01 | `happy-3-rounds` 回放 | 轮次、事件序列、终态、分数 | **已对齐**（89 事件 × 3 种分块） |
| J-02 | `duplicate-ship` | 告警标签 `duplicate_ship` 一致 | **已对齐**（90 事件 × 3 种分块） |
| J-03 | `malformed-unbalanced` / `malformed-oversize` / `missing-artifact` | 退化原因标签一致 | **已对齐**（36/1/33 事件，错误类型分别为 Malformed/Oversize/MissingArtifact） |
| J-04 | 面板权重与阈值（critic 0.4 / brand 0.2 / a11y 0.2 / copy 0.2，designer 0.0） | 数值逐位 | **已对齐**（`contract-harness` 28 例：默认值、常量表、配置校验结论、剧场语法剥离） |
| J-05 | 加权合成分（缺席角色重分配权重，零权重返回 0） | 1e-9 | **已对齐**（`scoreboard-harness` 8 例） |
| J-06 | 收敛判定与兜底（`ship_best`/`ship_last`/`fail` 与同分取后） | 逐例 | **已对齐**（14 例决策 + 18 例兜底） |
| J-07 | 剧场语法剥离（`stripCritiqueGrammar`） | 逐字节 | **已对齐**（28 例契约 golden 内含 10 种文本） |
| J-08 | 编排状态机（轮次折叠、SHIP 规范化、六种终止路径、SSE 帧） | 表驱动（源码推导） | **已对齐**（`od-jury::orchestrator`，9 例） |
| J-09 | 上线棘轮（升/保/降，含原因文案与浮点窗口防御） | 逐字节 | **已对齐**（`ratchet-harness` 17 例） |
| J-10 | 上线开关 `rollout.ts` 与 sqlite 持久化 | — | 移交 `od-server`（两者都是 I/O：读环境变量 / 写库） |
| J-11 | 终态只发一次（shipped/degraded/interrupted/failed） | 事件计数 | **已对齐**（状态机每个分支只补一条终态事件，超时路径为 ship + failed 配对） |
| J-12 | 持久化行（runs / rounds） | 逐字段 | 移交 `od-server`（需要 sqlite） |

## 5 后端

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| S-01 | 路由路径、方法、状态码 | 逐项 | **改按页面计价**（见 `rust/CALLED.md` 与 `rust/SURFACE.md`）；明确不做的域一律 501 |
| S-10 | `DELETE /api/projects/:id`（404 形状、取消运行后再删） | 录制 delete-project-missing + 实测 | **已对齐**（顺序照抄上游；真删后再删回 404 `PROJECT_NOT_FOUND`） |
| S-11 | `GET/PUT /api/projects/:id/tabs` | 上游 `listTabs`/`setTabs` 形状 | **已对齐**（快照优先、行表回退、400 形状；单元往返一致） |
| S-12 | 发给 agent 的正文 = 指令切片 + 用户请求 | 上游 `composeChatAgentTextPayload` 结构 | **已接线**（指令串由上游生成嵌入；真模型口吻实测正确） |
| S-13 | `GET /api/projects/:id/share-state` 的「从未分享」形状 | 逐字段（前端 `isProjectShareHistory` 四个条件） | **已对齐本地语义**（200 + `projectId/hasEverShared:false/bindingExists:false/publications:[]`、`cache-control: no-store`）；与上游 409 的差异已登记 |
| S-14 | 删除项目的完整前置（分享状态可读 → 删除 → 列表消失 → 重删 404） | 页面旅程序列 | **已对齐**（`parity/journey-page.mjs` 5 条断言；门禁类 bug 必须用 UI 路径验收，curl 通不算） |
| S-15 | 单机构建的「事实上的没有」端点（13 个：analytics/config、active、vela/status、plugins、media/config、composio/config、memory、memory/extractions、github/open-design、live-artifacts、collab/status、comments、media/tasks） | 形状逐字段 | **已对齐本地语义**（200 + 空形状；上游因无身份回 401/409/503 的差异已登记） |
| S-20 | `PUT .../messages/:mid`（客户端事件落库） | 上游语义 + 回 `{message}` | **已对齐**（id 不匹配 400、会话不存在 404、createOnly 保留旧行）；这是白屏重试循环的根源 |
| S-21 | `GET /api/runs/:id` | 上游 `statusBody` 最小子集 | **已对齐**（内存注册表 + 项目/会话索引；未知 run 404） |
| S-22 | `GET /api/memory/events` 是常挂 SSE | `text/event-stream` + 不回 501 | **已对齐**（单测 `memory_events_is_sse_not_501`） |
| S-23 | `GET/PUT /api/project-locations`（内置项在前） | 录制形状 | **已对齐**（内置 `id=default`、`builtIn:true`；`locations` 非数组→400 已录制） |
| S-24 | 项目目录解析（`metadata.baseDir` 优先） | 上游 `resolveProjectDir` | **已对齐**（绝对路径生效、脏数据回退；`files`/`folders`/`preview`/`runs`/`delete` 全量改用） |
| S-25 | 建项目按 `projectLocationId`/默认位置落目录 | `<location>/<projectId>` + `baseDir`/`projectLocationId` | **已对齐**（未知位置 400；默认位置端到端验证） |
| P-08 | 发给 agent 的 cwd 提示（`## Design Files workspace`） | 逐字节（4 例 golden） | **已对齐**（`parity/cwd-hint-cases.json`，真模型思考中确认收到绝对路径） |
| S-26 | `POST /api/dialog/open-folder`（原生选择器） | 录制：成功 `{path}`、取消 `{path:null}`、跨源 403 | **已对齐**（三平台命令对齐上游；stdout 解析有单测；真实弹窗需人工点一次） |
| S-27 | 默认项目根 `~/opendesign` + 历史迁移 | 迁移幂等/不覆盖/不阻断；写回 `baseDir` | **已对齐**（启动实测迁移 1 个项目；单测 3 例） |
| S-28 | 四个空事实端点（connectors/discovery、message-center-public、codex-pets、aihubmix/models） | 录制形状 | **已对齐**（message-center 与上游空态完全一致；其余为定位于空，已登记） |
| S-29 | 删除项目的目录边界 | 只删“我们建过的”目录（根/位置之下 + 名字=projectId） | **已对齐**（3 个单测：可删/用户目录不删/根不删） |
| S-30 | 发给 agent 的正文含对话历史 | 上游 `composeChatUserRequestForAgent` 非续跑分支 | **已对齐**（`compose_run_body`；真实两轮「继续」直接交付，不再反问） |
| S-31 | 事件落库（`events_json`）与产物（`produced_files_json`） | 前端 `build-turn-blocks` 认识的 kind | **已对齐**（`turn_events`；刷新后事件可重建） |
| S-32 | `GET /api/projects/:id/events` SSE | 录制：未知项目 404；`ready` 帧 | **部分**（`ready` + 保持连接；`file-changed` 待接） |
| S-33 | `GET .../conversations/:cid` | 上游无此 GET → 404 | **已对齐**（JSON 404；与 express HTML 差异已登记） |
| S-34 | `GET /api/projects/:id/raw/<path>`（预览数据源） | 录制 fixture：状态/头/body | **已对齐**（`spec/cases/http/raw-*.json`；MIME、ETag、304、CORS null、404 形状逐项比对） |
| S-35 | Vite 目录预览（dev 入口 → dist + `/assets/` 重写） | 上游实测行为 | **已对齐**（单测 + fixture） |
| S-36 | 多文件预览（相对引用的 css/svg 可单拉） | 录制 fixture | **已对齐**（`raw-multi-*`） |
| S-16 | `PATCH /api/projects/:id`（改名/元数据） | 语义 + 响应 `{project}` | **已对齐**（`lastUserQueryAt` → 400、不存在 404、合并写回；改名实测往返） |
| S-17 | 客户端白屏/异常可观测 | 服务器侧证据 | **已建立**（`POST /api/observability/event` 落盘 `logs/client-diagnostics.jsonl`；静态缺失落盘 `logs/static-miss.jsonl`） |
| S-18 | 渲染异常不再白屏 | 错误边界 + 错误文本 | **已建立**（`main.tsx` 的 `CrashBoundary`，实测未触发但已编译进产物） |
| S-19 | 动态导入失败可恢复 | 重试 → 限流刷新 → 错误页 | **已建立**（`main.tsx` 的 `loadApp`） |
| S-02 | SSE 帧编码（`event:` / `data:` / 空行，多帧拼接） | 逐字节 | **已对齐**（`od-server::sse`，5 例；与上游每个写入点同一形状） |
| S-06 | 项目显示状态合成（`normalize` / `compose` / `brandAware`） | 逐例 | **已对齐**（`od-server::project_status`，6 例：awaiting_input 优先、starting→running、品牌只在 not_started 借用） |
| S-03 | 错误响应体 | 逐字节 | **部分**（产物端点的四种 404 / 一种 400 已对齐） |
| S-04 | `critique_runs` 表结构、状态白名单、`rounds_json` 两种编码 | 逐字节 | **已对齐**（`od-server::store`，5 例） |
| S-05 | 影子对跑机制（同一请求双打、状态码/类型/字节比对） | 逐例 | **已建立**（`parity/shadow.mjs`） |
| S-07 | 批次划分（418 条 → 112 批，读先写后） | 批 | **已建立**（`parity/batches.mjs` → `batches.json`） |
| S-08 | `GET /api/projects` 与 `GET /api/projects/:id` | 逐字节 | **已对齐**（`od-server::projects`，8 例：未绑定过滤、元数据解析、等待输入判定、响应形状） |
| S-09 | `GET /api/projects/:id/conversations` | 逐字节 | **已对齐**（`od-server::conversations`：SQL 照抄上游四段 CTE，4 例：排序与 comment-anchor 过滤、计数与时长、usable 事件回退、坏 JSON 不炸） |

## 6 壳与前端

| 编号 | 行为 | 粒度 | 状态 |
| --- | --- | --- | --- |
| H-01 | URL → 静态文件（哈希资源、目录 index、query/fragment 忽略） | 逐例 | **已对齐**（`od-shell::static_site`，7 例） |
| H-02 | 路径穿越防护（`..`、`%2e`、`%2f`、盘符与绝对路径） | 逐例 | **已对齐**（6 种恶意路径全部拒） |
| H-03 | MIME 表（js/css/wasm/字体/图片） | 逐项 | **已对齐** |
| H-04 | SPA 回退策略（无扩展名 → `index.html`；缺资源 → 404） | 逐例 | **已对齐**（2026-12-02 修正：此前宣称已对齐但实现落到了 501 兜底，导致旧 chunk 加载失败即白屏；现为真 404，`missing_static_asset_is_404_not_501` 钉住） |
| H-05 | 前端构建产物接入 | — | **已通**（Vite 构建 3825 模块 / 37MB，`od-server` 同源托管，深链回落 200） |
| H-06 | Tauri 2 窗口与 WebView | — | open（需要真机 WebView，CI 里无法证明） |

## 探针进度

先用三个小单元验证“不建 napi 桥、靠 golden 逐字节比对”这个方法可行，再铺开。

| 探针 | 目标 | 上游体量 | 状态 |
| --- | --- | --- | --- |
| A | `craft.ts` → `od-core` | 106 行 | **已通过**：`crates/od-core/src/craft.rs` + `parity/craft-harness.ts`（3283 个用例，仓内保留 4682 行采样） |
| B | `critique/parser.ts` + `critique/parsers/v1.ts` → `od-jury` | 770 行 | **已通过**：`crates/od-jury/src/v1.rs` + `parity/jury-harness.ts`，15 个 golden 用例（5 fixture × 3 分块）逐事件一致 |
| C | `contracts/api/question-form-markup.ts` + `api/run-completeness.ts` → `od-verify` | 634 行 | **部分通过**：question-form 判定子集（开标签、正文可渲染性、闭标签查找）已对齐 45 个 golden 用例；`run-completeness.ts`（截断、未完成、已认证 done 标记）待做 |

已从 golden 得到、必须在移植里保住的事实：

1. 分块边界不影响事件序列：1 字节、7 字节与整块发送得到完全相同的事件序列。
2. 出错前已发出的事件必须保留：`malformed-unbalanced` 先发 36 个事件再报 `MalformedBlockError`；`missing-artifact` 发 33 个事件后报 `MissingArtifactError`；`malformed-oversize` 只发 1 个事件（`run_started`）就报错。
3. 错误类型是契约的一部分：`OversizeBlockError` / `MalformedBlockError` / `MissingArtifactError` 三者在回放中可区分。

## 记法

- `已对齐`：有 golden 且 diff 为空，命令写入 `rust/DECISIONS.md` 的「怎么验」。
- `open`：尚未开始或尚未通过。
- 新增行为先加一行，再写代码；没有编号的行为改动视为范围外。
