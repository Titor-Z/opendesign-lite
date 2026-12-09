# OpenDesign Lite

单机、单用户、本地运行的设计工具：**纯 Rust 后端 + Tauri 2 桌面壳**，运行时零 Node、零云端依赖。
界面与行为对齐上游 OpenDesign，重写目标是在老笔记本上也能顺畅打开项目、跑完一轮设计生成。

- 前端：React + Vite 构建的静态产物，由本地服务同源托管
- 后端：`axum` + `rusqlite`，一条本机 HTTP/SSE 接口（默认 `127.0.0.1:7456`）
- 桌面：Tauri 2 包 WebView，内嵌同一份守护进程，没有 Electron / Next SSR / Node 常驻进程

## 下载安装

到本仓库的 **Releases** 页取对应平台的包：

| 平台 | 文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | `OpenDesign_<版本>_x64-setup.exe` | 双击安装到当前用户目录，免管理员。未签名，SmartScreen 提示时选「更多信息 → 仍要运行」 |
| macOS 11+（Intel 与 Apple Silicon 通用） | `OpenDesign_<版本>_universal.dmg` | 打开后把 `OpenDesign.app` 拖进「应用程序」。未公证，首次打开若被拦，执行一次 `xattr -dr com.apple.quarantine /Applications/OpenDesign.app` |
| Linux x64 | `OpenDesign_<版本>_amd64.AppImage` / `_amd64.deb` | AppImage 双击即可运行（Ubuntu 22.04 需 `libfuse2`）；deb 走包管理器，依赖 `libwebkit2gtk-4.1-0` |

安装包自带全部资源（设计系统、模板、技能、插件目录、前端产物），**运行时不需要联网取资源**。
用户数据（数据库、已安装插件、项目）写在各自的用户目录，升级不会覆盖：

| 平台 | 用户数据 |
| --- | --- |
| Windows | `%APPDATA%\OpenDesign` |
| macOS | `~/Library/Application Support/OpenDesign` |
| Linux | `$XDG_DATA_HOME/OpenDesign`（默认 `~/.local/share/OpenDesign`） |

项目默认建在 `~/opendesign`。

## 从源码运行

```powershell
# 1. 前端产物（Vite 静态构建）
cd web-vite
npm ci
npm run build

# 2. 后端 + 浏览器
cargo run -p od-server -- --port 7456        # 打开 http://127.0.0.1:7456
```

`odr` 还有两个子命令面：无参数时起服务并开浏览器，`odr mcp --daemon-url http://127.0.0.1:7456`
是给编程助手用的 stdio MCP 服务端。

## 打包桌面应用

```powershell
# Windows 本地出包（快速迭代用）
powershell -File scripts/build-desktop.ps1

# 三平台（GitHub Actions 矩阵：Windows NSIS / macOS dmg universal / Linux AppImage+deb）
git tag v1.0.0 && git push --tags
```

三平台安装包**无法**在本机产出：macOS 需要 Xcode 与 SDK，Linux 需要 `webkit2gtk`。可信产物一律由
`.github/workflows/desktop.yml` 生成，详见 `docs/Desktop.md`。

## 文档索引

| 文件 | 内容 |
| --- | --- |
| `AGENTS.md` | 主控文档：进度看板、认知修正、开发规范、发布记录指针 |
| `docs/Taolun.md` | 每轮讨论记录（`TaolunID`），决策的依据都在这里 |
| `docs/Release.md`、`CHANGELOG` | 版本更新记录 |
| `docs/Desktop.md` | 三平台安装/卸载、未签名提示、CI 分钟预算、已知限制 |
| `docs/Identity.md` | 产品名、二进制名、MCP 名与标识符的唯一来源 |
| `docs/LocalModifications.md` | 相对上游的全部本地化改动台账（`LM-xxx`） |
| `docs/Extensions.md` | 有意偏离上游行为的完整理由（`EXT-xxx`） |
| `docs/Design/DarkMode.md` | 配色体系与暗色模式规范 |
| `rust/SURFACE.md` | 明确不做的接口与能力 |

## 许可证

Apache License 2.0，见 `LICENSE`。本产品是 OpenDesign 的派生发行版：上游代码副本与资产来源、
本仓的修改记录见 `NOTICE`。
