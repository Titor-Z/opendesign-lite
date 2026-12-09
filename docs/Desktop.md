# 桌面应用（三平台）

这份文档回答：**桌面版怎么打出来、装到哪里、升级与卸载会发生什么、出问题时先看哪里。**

## 1. 产物形态

| 平台 | 产物 | 安装位置 | 备注 |
| --- | --- | --- | --- |
| Windows 10/11 x64 | `OpenDesign_<ver>_x64-setup.exe`（NSIS） | `%LOCALAPPDATA%\OpenDesign`（**当前用户**，不需要管理员/UAC） | 未签名 → SmartScreen「更多信息 → 仍要运行」 |
| macOS 11+ | `OpenDesign_<ver>_universal.dmg`（内含 `.app`） | 用户拖进 `/Applications` | universal：一份同时跑 Intel 与 Apple Silicon。未公证（ad-hoc 签名）→ 首次打开需 `xattr -dr com.apple.quarantine /Applications/OpenDesign.app` |
| Linux x64 | `OpenDesign_<ver>_amd64.AppImage` / `_amd64.deb` | AppImage 任意位置；deb 走包管理器 | AppImage 在 Ubuntu 22.04 需要 `libfuse2`；deb 依赖 `libwebkit2gtk-4.1-0` |

不出 `msi`、不出 `rpm`、不出 `arm64`（等真正有需求再加，见 `rust/SURFACE.md` 的同类判断）。

### 为什么三平台不能在本机一次打完

Tauri 不支持从 Windows 交叉编译 macOS（需要 Xcode 与 SDK），Linux 也需要 `webkit2gtk` 环境。
所以：**本地只打 Windows 用于迭代，可信产物一律由 GitHub Actions 生成**。

## 2. 安装包里的东西

```
<安装目录>/
  ODesign.exe               桌面壳（GUI 子系统；NSIS 快捷方式指向它）
  odr.exe                   sidecar：`odr mcp` 的 stdio MCP 服务端（被编程助手拉起）
  assets-vendor/            设计系统、模板、技能、478 个官方插件、社区宠物（163 MB）
  web-vite/dist/            前端产物（39 MB）
  assets-manifest.json      资源清单（7k+ 文件的 hash 前缀），用于安装完整性自检
```

**所有资源随安装包分发，运行时零网络取资源。** 这是刻意的：升级由安装包整体替换，
用户不需要「再下载一次资产」，也不受网络环境影响。

安装目录是**只读**的。所有写入都落在用户目录：

| 平台 | 数据库 / 日志 / 已安装插件 |
| --- | --- |
| Windows | `%APPDATA%\OpenDesign` |
| macOS | `~/Library/Application Support/OpenDesign` |
| Linux | `$XDG_DATA_HOME/OpenDesign`（默认 `~/.local/share/OpenDesign`） |

项目默认建在 `~/opendesign`（可用环境变量 `OD_PROJECTS_DIR` 覆盖）。

## 3. 构建

### 本地（Windows）

```powershell
# 推荐：用预编译的 tauri CLI（秒装，不编译 Rust CLI）
npm i @tauri-apps/cli@^2 --no-save --no-package-lock

# 打包（会自动跑前端构建 → 资产清单 → 校验 → sidecar → 打包）
powershell -File scripts/build-desktop.ps1
```

安装包输出在 `target/release/bundle/nsis/`（workspace 的 `target/`，不是 crate 目录下）。

若不想用 npm：也可以 `cargo install tauri-cli --version "^2"`，但那条路要把 CLI 完整编译一遍（很慢），
脚本两种都认。

### CI（三平台）

- `push` / `PR`：只在 `ubuntu-22.04` 跑「凭据扫描 → 前端构建 → 资产清单+大小写 → 身份+台账 → `cargo test`」，约 10 分钟，**不产安装包**。
- `tag v*` 或手动 `workflow_dispatch`：三平台矩阵出包并挂 Release。
- 手动时可用 `only` 输入只打某个平台（`windows` / `macos` / `linux`）。

### Actions 分钟预算（私有化之后要按钱算）

公开仓库不限额；私有仓库免费 2000 分钟/月，且 **macOS 按 10× 计费**：

| 平台 | 实测/估算 | 计费分钟 |
| --- | --- | --- |
| Linux (`ubuntu-22.04`) | ~10 min | 10 |
| Windows | ~15 min | 15 |
| macOS（universal） | ~15 min | 150 |
| 合计一次全量发布 | — | **≈175** |

即私有化后每月约 10 次全量发布。日常迭代走本地 Windows 脚本，或 `only=windows`。

## 4. 运行时依赖（用户机器上）

| 平台 | 需要什么 | 说明 |
| --- | --- | --- |
| Windows | WebView2 运行时 | Win11 自带；Win10 多数已随 Edge 安装 |
| macOS | 系统自带 WKWebView | 无额外依赖 |
| Linux | `libwebkit2gtk-4.1` | deb 会自动装；AppImage 自带 |
| 全部 | **`node` 与 `pi`（编程助手）** | 聊天功能需要；见下一节 |

## 5. GUI 进程的 PATH（最容易踩的坑）

桌面应用不是从 shell 启动的：macOS 从 Finder 启动时 `PATH` 只有
`/usr/bin:/bin:/usr/sbin:/sbin`，Linux 经 `.desktop` 启动同理。于是 `pi`、`node`、
编辑器会「全都没装」。

处理方式（`crates/od-env`）：按平台解析一份**真实可用 PATH**，并统一供给
`which` 探测与子进程启动：

- macOS：`/bin/zsh -lc 'printf %s "$PATH"'` + `/opt/homebrew/bin`、`/usr/local/bin` 兜底；
- Linux：`/bin/sh -lc` + `/usr/local/bin`、`~/.local/bin`；
- Windows：环境 `PATH` + `%APPDATA%\npm` + `%LOCALAPPDATA%\Programs`。

排查顺序：设置页「本地模式」是否显示 `pi` 可用 → `odr` 的启动日志 → 手动 `which pi`。

## 6. 故障排查

| 现象 | 先看哪里 |
| --- | --- |
| 窗口白屏 | `<data>/logs/missing-calls.jsonl` 与 `static-miss` 记录；确认 `assets-manifest.json` 校验通过 |
| 设置页提示「安装不完整」 | 这是刻意设计：缺资源时窗口会导航到说明页，并写 `<data>/logs/integrity.jsonl`（含缺失文件清单）。重跑安装包即可，用户数据不受影响 |
| 插件列表为空 | `assets-vendor/plugins/_official` 是否随包；数据库里 `installed_plugins` 行数 |
| 聊天下不去 | 设置页 `pi` 是否可用；`node` 解析结果；macOS 必须从 Finder 启动测，不要从终端测 |
| 端口被占 | 守护进程会在 7456 起顺延 20 个端口；窗口加载的是真实端口，无需手工改配置 |
| 二次启动又开一个 | `single-instance` 插件应聚焦已有窗口；若失效，检查是否装了多份 |

## 7. 已知限制

1. **未签名**：Windows 有 SmartScreen 提示、macOS 有 Gatekeeper 拦截（需一次 `xattr`）。
   要消除，需要 Windows 代码签名证书与 Apple Developer ID + 公证，属后续工作。
2. **无自动更新**：升级需下载新安装包覆盖安装；用户数据（`AppData` / `Library` / `XDG`）不受影响。
3. **不提供 msi/rpm/arm64**：见 §1。
4. **卸载前必须先退出程序**：NSIS 卸载器在文件被占用时会静默失败（实测遇到：WebView2 子进程未退出时卸载返回 0 但目录仍在）。先关窗口，再卸载。
5. **安装包约 200 MB**：主要是 `assets-vendor` 的插件素材（安装后 238 MB，安装包 100.3 MiB）。
6. **首次启动较慢（安装包实测 22.5 s）**：要把 478 个随包插件的内容摘要算一遍（149 MB）；
   之后约 **4 秒**。**窗口本身在进程启动后立即显示占位页**，不等待扫描。数字见 `parity/PERF.md`。
