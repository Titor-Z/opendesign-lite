# 本机性能基线（M0）

对应待办 `TD-65362cab-d42a-402a-923c-a44ceb5877b6`。数字由 `node parity/bench.mjs` 产出，
`release` 构建后重跑一次再更新本表。

测量环境：本机（Windows / x86_64），`debug` 构建，服务以 `target/debug/od-server.exe` 启动，
静态产物为 `web-vite/dist`。

## 一、数字（debug，3 次取平均）

| 指标 | 数值 | 说明 |
| --- | --- | --- |
| 冷启动 | **195 ms**（首轮 447 ms，热盘 69 ms） | spawn 到 `/api/health` 首次 200；首轮含磁盘冷读 |
| 常驻内存 | **8 MB** | 进程 RSS，空项目、单连接 |
| `GET /api/projects` | **4 ms** | 空库 |
| `GET /`（index.html） | **6 ms** | 3.6–11.8 ms |
| 入口 JS 获取 | **80 ms / 6.76 MB** | 只是传输，不含浏览器解析与执行 |
| 产物总体积 | **37.6 MB / 365 文件** | 其中 `percentages-*.js` 8 MB（shiki 语言包） |

## 二、这些数字说明了什么

1. **后端不是瓶颈**：8 MB 常驻、毫秒级响应。老笔记本的压力全部来自前端体积。
2. **首屏的真正成本在浏览器侧**：6.76 MB 入口 JS 必须被解析、执行、挂载 React，
   这一段机器量不到（无头浏览器也不等于用户的 WebView）。**必须人眼看**：
   请在目标机器上打开 `http://127.0.0.1:7456/` 并记首屏耗时。
3. **优先优化项已确定**：`percentages-*.js` 8 MB（shiki 全语言）+ 入口 6.76 MB。
   方向：语言包按需加载、入口按路由拆分。收益会远大于任何后端优化。

## 三、待补

| 项 | 状态 |
| --- | --- |
| release 构建下的同口径数字 | 待做（`cargo build --release`） |
| 首屏时间（人眼 / WebView） | 待本机实测填写 |
| 首 token 延迟 | 已有：真 pi + 免费模型 **3.0 s**（`parity/journey-real.mjs`） |
| 打开已有项目（100 文件）耗时 | 待做（需要先实现 `files` 接口） |


## 五、运行时对比（Rust / Node / Bun）

同一件事——返回 `{"projects":[]}`——在三种运行时下各起一个服务测：
Rust 用本仓库 **release** 构建的 `od-server`，Node 用 `node:http`，Bun 用 `Bun.serve`。
脚本：`node parity/bench-runtimes.mjs`。

| 运行时 | 冷启动 | 串行 200 次（每请求） | 并发 50×4（每请求） |
| --- | --- | --- | --- |
| Rust（od-server, release） | 128 ms | 1.66 ms | 0.94 ms |
| Node 24 | 7 ms | 1.07 ms | 0.47 ms |
| Bun 1.4 | 6 ms | 0.79 ms | 0.33 ms |

### 这张表怎么读（重要，不要外推）

1. **两边做的工作量不同**：Rust 那条路径要加锁、查 sqlite、序列化行；
   Node/Bun 只是返回一个常量。这个对比只能说明「固定开销的量级」，不能说明
   「谁处理真实请求更快」。
2. **冷启动噪声大**：首次跑 Node 是 187 ms，热起来后 7 ms；Rust 的 128 ms 里
   大部分是打开 sqlite 并执行 60 张表的建表语句，而不是运行时本身的开销。
3. **结论**：在本机这个量级上，**Rust 在单请求速度上没有优势**，
   Bun 甚至更快。把本项目的主要收益说成「后端更快」是不准确的。

## 六、那为什么还要换 Rust

不是为了单请求速度，是这四条：

| 收益 | 具体表现 | 与 Node/Bun 的差别 |
| --- | --- | --- |
| **运行时依赖消失** | 发布物是单个 exe，不需要 node/bun、不需要 node_modules | 上游 daemon 要 34 个直接依赖、上千个传递依赖 |
| **内存可预测** | 无 GC、无常驻堆增长；本机 8–9 MB | Node/Bun 有 GC 与堆预留，长跑会膨胀 |
| **故障面小** | 无解释器、无原生模块 ABI 匹配问题 | `better-sqlite3` 这类绑定换 Node 版本就要重编 |
| **启动确定性** | 启动 = 打开库 + 建表，路径固定 | Node 要解析并编译 TS/JS，模块图越大越慢 |

### 关于「首屏」

首屏时间由**前端 JS 体积**决定，与后端是 Node 还是 Rust **无关**——
两边下载执行的是同一份 React 包。所以：

- 「换成 Vite 静态产物」这件事，直接减少首屏成本（去掉了 Next 运行时）；
- 「换成 Rust 后端」这件事，直接减少的是**进程成本与依赖**，不是首屏。

两件事都值得做，但收益落在不同的指标上。此前把两者混为一谈是错的。

## 七、测量脚本

| 脚本 | 量什么 |
| --- | --- |
| `parity/bench.mjs` | 本仓库自身的冷启动/内存/API/静态资源 |
| `parity/bench-runtimes.mjs` | Rust vs Node vs Bun 的固定开销对比（含并发） |
| `parity/journey-real.mjs` | 真 pi 一轮的首 token 延迟（本机 3.0 s） |

## 八、复现

```powershell
cd D:\opendesign-lite
cargo build -p od-server
node parity/bench.mjs
```
