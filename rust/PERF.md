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

## 四、复现

```powershell
cd D:\opendesign-lite
cargo build -p od-server
node parity/bench.mjs
```
