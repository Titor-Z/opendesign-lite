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

## 当前结果（5 个端点）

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
