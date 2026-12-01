# 本期不做（Out of scope）

记录本期的范围边界、理由与重新评估的条件。进入本清单的行为不做验收，
也不会出现在 `rust/ACCEPTANCE.md` 里。

判断依据是项目初衷：核心是**提示词与规范资产、调度与控制、验收、评审**，
其余属外围。外围能力缺失不影响核心产出质量，但会让产品不完整，因此逐项记录。

## 1 媒体与文档管线

| 能力 | 上游实现 | 不做的理由 | 未来接入方式 |
| --- | --- | --- | --- |
| 视频合成 | `remotion` | 依赖 Chromium 渲染，与 Rust 运行时模型冲突；上游无替代实现 | 独立二进制 sidecar，不引 Node |
| 视频转码 | `@ffmpeg-installer/ffmpeg` | 外部二进制，不属于应用逻辑 | 直接调用系统或随包分发的 `ffmpeg` |
| PDF 导出 | `pdf-lib` | 独立产品能力，与核心设计链路无耦合 | Rust 库（如 `printpdf`）单独实现 |
| PPTX 导出 | `pptxgenjs` | 同上 | Rust 库（如 `pptx-rs` 类方案）单独实现 |
| 图片处理 | `sharp` | 需要原生二进制 | Rust `image` crate（已在 analyze 中标为 fit=good） |

## 2 应用外壳中不移植的部分

| 部分 | 上游实现 | 处理方式 |
| --- | --- | --- |
| 桌面壳 | Electron 41 | 由 Tauri 2 取代，不移植 |
| 打包与更新 | `apps/packaged`、`tools/pack`、`packages/standalone` | 由 Tauri 的打包与更新取代 |
| 开发编排 | `tools/dev`、`tools/serve` | 由本项目的 cargo / Tauri 命令取代 |
| Web 服务进程 | `apps/web/sidecar`（Next SSR） | 由 Vite 静态产物 + `od-shell` 取代 |
| 终端壳 | `shells/terminal` | 不在本期 |

## 3 产品功能（本期不迁）

| 功能 | 上游位置 | 理由 |
| --- | --- | --- |
| 插件市场 / 社区 | `apps/web/src/components/plugins-home`、`community-pets-sync` | 与核心设计链路无关 |
| 计费与额度 | BYOK 相关路由 | 本期按 BYOK 直连，不做计费 |
| 协作 | `packages/*/collab`、`vela-*` | 需要服务端，超出单机目标 |
| 分析埋点 | `posthog-node`、`prom-client` | 可在 Rust 侧另行实现，不影响行为等价 |
| Onboarding / 宠物 | `apps/web/src/components/pet`、`desktop-pet` | 界面附属功能 |
| 多语言 | 19 种语言包 | 先 zh-CN 与 en |

## 4 明确禁止的实现方式

这些不是"以后再说"，而是本项目不再使用的技术选择（见 `rust/DECISIONS.md` ADR-007）：

1. Node/Bun 常驻进程。
2. Electron 外壳。
3. Next.js SSR。
4. napi-rs 绑定。
5. 发布物中出现 `node` 或 `node_modules`。

Node/Bun 仅允许出现在构建期（打包前端、生成 golden、运行上游真值脚本）。

## 重新评估的条件

任一条成立时，把对应条目从本清单移出并补进验收矩阵：

1. 核心四层（`od-core`、`od-flow`、`od-verify`、`od-jury`）全部通过验收。
2. 有用户明确要求某项外围能力，且该能力不引入 Node 运行时。
3. 上游把某项外围能力并入核心链路（此时它自动进入范围）。
