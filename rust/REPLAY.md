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

## 当前结果（10 个端点，逐步收敛）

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

## 未登记差异（已知但没对齐，下一轮处理）

按流程：没对齐的差异必须登记，不能靠"反正页面可用"糊过去。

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
| `GET /api/projects/:id/workspace-scope` | 未绑定项目返回 `{scope:"unbound"}`（routes/project/index.ts:5164） | 没实现 → 501 | 200 `{scope:"unbound"}`；项目不存在 404。**前端轮询它（一次会话 215 次），501 会让页面每隔几秒重置成空白** |
| agent 的工作目录 | 上游按项目目录启动 agent（opencode `--dir`、pi 的 cwd 同样是项目目录） | 用服务进程的工作目录启动 → agent 回答的是「当前项目」而不是用户的项目 | `spawn_pi_in(cwd)` 指向 `<data>/projects/<id>`；假 agent 回显 cwd 做断言 |

这两项都印证了同一个问题：**没有对照原实现的行为，只按前端调用硬凑**，轮询端点的语义（是"事实"还是"能力"）和工作目录这种隐形契约都猜不到。
`workspace-scope` 属「事实上的没有」→ 按 `rust/SURFACE.md` 的规则给 200 + 空形状，不是占位。