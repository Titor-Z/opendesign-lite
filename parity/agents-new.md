## 4 开发规范

### 对齐与验收（硬规则，优先级最高）

本项目是 OpenDesign 的**纯 Rust 移植**：功能接口与实现必须与上游高度一致，
每一步的验收与审查**必须使用 rust-anything MCP 的工具**。具体强制项：

1. **拆解用 `analyze`**：先 `rust-anything analyze <上游仓库>` 生成单元清单（484 单元），
   按波次推进；不许凭感觉切文件。清单入库为 `rust/ANALYZE-UPSTREAM.md`。
2. **新端点先 `app record`**：实现任何服务端端点之前，先用
   `rust-anything app record` 从**上游原 daemon** 录下真实行为（含错误形状、
   校验顺序、响应字段），再实现。不许从前端调用反推形状就动手。
3. **实现后必须 `app replay`**：每一处改动跑 `rust-anything app replay`，
   通过或给出登记理由（写入 `rust/REPLAY.md` 的未登记差异表），不许"先用着再说"。
   用自写旅程脚本**不能替代** replay——它只覆盖开发者想到的路径。
4. **单元 `bridge` → `record` → `diff`**：纯函数单元按工具契约建 crate，
   完成判据是 `diff` 全绿 + `gate` 通过；已有手工 golden 的要逐步迁移。
5. **行为差异不掩盖**：凡是"看起来能用但实际不一致"（响应字段名、校验顺序、
   轮询语义、隐形契约如子进程 cwd），一律先录后改、先对后上。
6. **SSE 等流式**：`app record` 录不到流的，用"抓上游原始字节存 fixture 再逐帧比对"
   的等价手段对齐，同样要留记录。

历史教训（已多轮验证）：跳过上述流程造成的 bug——`content-type` 缺 charset、
`etag` 缺失、`runId` 形状（`run.id` vs 顶层 `runId`）、404 校验顺序、
workspace-scope 轮询 501 导致页面周期性空白、agent 用服务进程 cwd 启动导致回答错位——
全部是"读代码 + 自写测试"发现不了、replay 一轮就抓出来的。

- 尽量使用 OOP 面向对象的模式来设计模块、拆分模块，同时融入编程界的设计模式来做架构