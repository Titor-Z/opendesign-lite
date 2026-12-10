# Release 版本更新记录

版本号倒序排列。每条记录以书记员身份书写，陈述句与重点提炼，剔除情感语句与语气词。
每条含 `TodoLists[]`，聚合本次发布的 TodoID。

---

## 0.2.1

发布时间：2026-12-10

**范围**：可用性修复——自定义提供方 + bun 安装的 agent CLI 检测。

**更新内容**

1. 自定义提供方：`AppConfig.customProviders` 持久化列表（名称 / 协议 / Base URL / 模型清单 / 可选 API Key）；厂商候选集改为「内置 `KNOWN_PROVIDERS` + 自定义条目」合并，自定义条目优先命中。
2. 管理界面：新增 `CustomProvidersDialog`（增删改），欢迎界面与设置页共用同一对话框；协议条下方多一行文字入口，不打断填写流程。
3. 选中预填：选中自定义条目时一次写入 Base URL、默认模型与自带 Key；协议槽位（`apiProtocolConfigs`）仍是运行期唯一真值。
4. 域对象 `CustomProviderRegistry`（不可变值对象）+ 纯函数算法，与 React 的不可变数据流一致，不会出现两份真相。
5. CLI 检测：`od_env` 兜底目录补齐 `~/.bun/bin`、`~/.bun/install/global/bin`、`~/.npm-global/bin`、`~/.volta/bin`、`~/.deno/bin`、`~/.asdf/shims`、`mise/shims`，并读 `BUN_INSTALL` 与 `OD_EXTRA_PATH`。
6. 登录 shell 改为多档合并：`zsh -ilc`（能读到 bun 写入的 `.zshrc`）优先，`zsh -lc`、`bash -lc` 兜底；每档 1.5 s 超时保护 + `__OD_PATH__` 标记取样，避免交互式 shell 挂死守护进程。
7. 启动链兼容 bun：`pi-launcher.js` 的 JS 运行时按 `node` → `bun` 回落，修掉「检测到但启动失败」。
8. `which` 三份实现收敛为 `od_env::which` 一份；`host_tools::probe` 保留并注明「正斜杠拼接是为逐字节对齐上游 `resolvedPath`」。
9. 新增自检接入 CI：`parity/check-custom-providers.mjs`（14 项）、`parity/custom-provider-i18n.mjs`（18 键 × 19 语言），与 `check-dark` / `appearance-i18n --check` 同作业执行。
10. 已知限制：`POST /api/runs` 恒走 `pi`，选 `opencode` 只影响选择本身（事件流解析待录 golden）。

**验证**

- `cargo test --workspace` 全绿；`od-env` 新增 5 项单测（bun 目录 / `BUN_INSTALL` / `OD_EXTRA_PATH` / 标记解析 / 超时杀进程）。
- `web-vite` 构建通过；`check-custom-providers`（14 项）、`check-dark`、`check-case`、`check-identity`（36 项）、`check-secrets`、`check-local-mods`（30 台账 / 20 组标记 / 84 文件差异）、两个 i18n 检查均通过。
- **未做人工验收**：macOS 上用 bun 安装 `pi` / `opencode` 后从 Dock 启动、以及自定义厂商从新增到重启后的完整回路，需在真机上补验；两条 TD 因此随本版发布但保留待验标记。

**TodoLists[]**

- `TD-a1c4e7f2-3b95-4d18-8e60-7c2f9a1b4d38` 自定义提供方（名称 / URL / Key / 模型）
- `TD-b8d2f5a1-6c47-4e93-9a15-2d7b3f8c0e26` bun 安装的 agent CLI 在 mac 上检测不到

---

## 0.2.0

发布时间：2026-12-10

**范围**：可安装的三平台桌面应用（Windows / macOS / Linux）。

**更新内容**

1. 新增桌面壳 `crates/od-desktop`（Tauri 2）：本进程内启动守护进程，拿到真实端口后再建窗口加载，避免白屏竞态；关窗先停服务再退进程。
2. 三平台安装包：Windows NSIS（当前用户安装）、macOS dmg（universal）、Linux AppImage + deb；图标由 `scripts/make-icons.ps1` + `parity/make-icons.mjs` 生成（不依赖 tauri-cli）。
3. 资源与工作目录解耦：新增 `paths::asset_root()` / `OD_ASSET_ROOT`，替换 12 处写死的 `assets-vendor/...`；安装后资源位于只读安装目录。
4. 新增 `crates/od-env`：平台 PATH 解析（登录 shell + 常见目录）、三平台数据目录、可执行文件查找；修复桌面启动后 `pi`/`node` 被判为未安装。
5. 守护进程启动逻辑抽到 `od-server::daemon`；端口占用自动顺延，命令行与桌面壳共用。
6. 安装完整性：`assets-manifest.json`（7142 文件 / 186.6 MB）+ 校验模式；启动后后台比对，缺资源时显示说明页并记 `logs/integrity.jsonl`；新增大小写敏感审计与凭据扫描脚本。
7. 启动体验：窗口先显占位页→后台校验与插件扫描→完成后跳转；随包插件加树指纹缓存（首次 22.5 s，之后约 4 s）。
8. 实测（Windows）：安装包 100.3 MiB、安装后 238 MB、常驻内存 34–67 MB，478 个插件可列；安装/启动/卸载全流程跑通。
7. 仓库合规：根 `LICENSE`（Apache-2.0）+ `NOTICE` + `README.md`；移出三个测试用 sqlite 库。
8. 文档：`docs/Desktop.md`（安装/卸载/未签名提示/CI 分钟预算/故障排查）、`parity/PERF.md`（实测数字）。

**TodoLists[]**

- `TD-b47e1d92-6c35-4a80-9f1e-2d5a8c3b7e60` 跨平台运行时补齐（PATH / 数据目录 / 资源根）
- `TD-3c9d5b71-8a4e-4f02-b6d3-7e1c9a25f084` 三平台桌面打包（Tauri 2 + GitHub Actions）
- `TD-d1a84f37-5b92-4e6c-8a70-6f3e2c9b1d84` 公开仓库合规与卫生

---

## 0.1.0

发布时间：2026-12-02

**范围**：项目文档体系与工程骨架建立。

**更新内容**

1. 建立主控文档 `AGENTS.md`，包含进度看板、讨论记录指针、认知修正、开发规范、发布记录指针与备注六节。
2. 建立讨论记录 `docs/Taolun.md`，回填项目启动阶段的六次讨论，每条含 `TaolunID` 与 `TodoIDS[]`。
3. 建立发布记录 `docs/Release.md` 与本文件 `CHANGELOG`。
4. 确立标识规则：`TaolunID` 为 `TL` 加时间戳，`TodoID` 为 `TD` 加 UUID。
5. 确立四步开发流程：记录讨论、进计划中、完成后进已完成、验证并发布前进入已发布。
6. 将迁移路线登记为九个待办，覆盖性能基线、Tauri 换壳、核心库、设计流程、评审流程、后端替换、前端瘦身与两项工程任务。
7. 既有里程碑 2 的提示词渲染与生产轮消息已达成与上游逐字节一致，作为核心库迁移的证据保留。

**TodoLists[]**

- `TD-c0a29991-b799-4eb9-970a-363d931e9da3` TD-DOC 文档体系落地
- `TD-a99ebb2b-5bf2-4cbe-8480-de73c3b64b3b` TD-GIT 版本库初始化
