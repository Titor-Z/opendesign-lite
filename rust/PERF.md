# 性能基线（列表页与首屏）

数字都是本机实测（Windows / Chromium 无头 / 本机 127.0.0.1），目的是**对比**，不是绝对值。
重跑：`node parity/perf-plugins.mjs`（API 部分）与无头探针脚本（页面部分）。

## 2026-12-03 基线（优化前 → 优化后）

| 指标 | 优化前 | 优化后 | 手段 |
| --- | --- | --- | --- |
| `GET /api/plugins` 传输 | 3,520,952 B（无压缩） | **980,912 B**（gzip）/ 825,499 B（br） | `CompressionLayer`（LM-011） |
| `GET /api/plugins` 重复访问 | 每次 3.5 MB | **304，0 B** | `Cache-Control: must-revalidate` + `If-None-Match`（LM-011） |
| 首屏页面传输（未登录落地页，`/community`） | 22,168 KB | **4,792 KB** | 压缩 + 把 excalidraw 挪出静态图（LM-012） |
| 入口 chunk（静态） | 7.98 MB | 7.61 MB | LM-012 |
| `percentages` chunk | 8.39 MB（首屏被拉取） | 1.09 MB | LM-012 |
| excalidraw + mermaid 所在 chunk | 在入口里 | 6.89 MB，**动态**（打开白板/图表才拉） | LM-012 |
| `/api/plugins` 服务端耗时 | 204 ms | 205 ms（压缩后 348 ms 首字节） | 压缩换传输量 |
| `/api/plugins` 浏览器内耗时 | 749–804 ms | 待重测（需已完成 onboarding 的 data 目录） | — |

## 首屏包归因（2026-12-03）

方法：临时把 `node_modules` 里每个包拆成独立 chunk 构建（不需要 visualizer），chunk 体积即包体积。
结果（未压缩字节）：

| 块 | 体积 | 何时加载 |
| --- | --- | --- |
| `index`（入口） | **7.6 MB** | 首屏 |
| `App` | 6.7 MB | 动态（项目页相关） |
| `@excalidraw/excalidraw` | 3.8 MB | 打开白板（LM-012 已改为动态） |
| `@shikijs/langs` + `themes` + `oniguruma` | 3.0 + 1.3 + 0.6 MB | 首个代码块渲染 |
| `mermaid` + `@mermaid-js/parser` | 1.4 + 0.7 MB | 首个图表渲染 |
| `cytoscape` / `jspdf` / `@xterm/xterm` / `katex` | 0.44 / 0.33 / 0.28 / 0.26 MB | 各自功能触发时 |

**结论**：库已经都在“用点加载”了（白板/代码高亮/图表/导出/终端），入口 7.6 MB 里
**绝大部分是上游应用源码本身**（`EntryShell`、`ProjectView` 等单文件上万行），不是第三方依赖。

**要再降只能拆视图**：`EntryShell` 把 home/plugins/community/project 等视图同时挂载
（用 `data-active` 切换，为了保留滚动与内部状态）。改成“首次访问才挂载”能再砍一半左右，
但会改变上游的视图生命周期语义，属于要慎重评估的改动，已登记 TD-5e8f2c94 的后续项。

## 列表渲染

| 页面 | 优化前 | 优化后 |
| --- | --- | --- |
| `/plugins` 首屏卡片数 | 478（全部挂载） | **60**，滚动到底每次 +60（LM-010） |
| `/community` 首屏卡片数 | 按 tab 全量 | **48**，每次 +48（LM-010） |

计数、过滤、搜索仍用全量数组，所以「共 N 个」这类文案不变。

## 已知限制

- 目标“三页首屏传输 < 3 MB”暂**未达到**：实测 4.8 MB。剩余体量集中在入口 chunk（7.6 MB 未压缩 / ~2.2 MB gzip），
  而它是**应用源码本身**，不是能懒加载的第三方库（归因见上一节）。下一步只能拆视图（见 TD-5e8f2c94）。

- 页面级数字来自**未完成 onboarding** 的 data 目录（落地页），`/plugins` 网格本身需要已完成引导的库；
  等有稳定的 onboarding 种子后再补一栏网格首屏数字。
- `percentages` chunk 里仍有 three/d3/mermaid 的痕迹（合计 1.09 MB），属于落地页 hero 与图表渲染；
  进一步拆分的收益小于维护成本，暂不做。
