<#
.SYNOPSIS
  本地打 Windows 桌面安装包（NSIS）。三平台的可信产物由 GitHub Actions 生成。

.DESCRIPTION
  固定顺序（任何一步失败即中止，避免打出「包里资源不全」的安装包）：
    1. 前端构建        cd web-vite && npm run build
    2. 资产清单        node parity/build-assets-manifest.mjs
    3. 校验            check-secrets / check-case / check-identity / check-local-mods / manifest --check
    4. sidecar         cargo build -p od-server --release 并复制成 odr-<triple>.exe
    5. 打包            cargo tauri build

  前置：`cargo install tauri-cli --version "^2"`（只需一次）。tauri-cli 编译量很大，
  所以本脚本只检查它是否存在，不自动安装。

.PARAMETER Debug
  打 debug 版（更快，产物在 target/debug，不生成安装包）。

.PARAMETER SkipChecks
  跳过第 3 步校验（只在你明确知道为什么时才用）。

.EXAMPLE
  powershell -File scripts/build-desktop.ps1
#>
[CmdletBinding()]
param(
  [switch]$Debug,
  [switch]$SkipChecks
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step($message) {
  Write-Host "`n=== $message ===" -ForegroundColor Cyan
}

# 1) 前端产物：不入库，必须现构建。
Step '前端构建（web-vite）'
Push-Location (Join-Path $root 'web-vite')
try {
  if (-not (Test-Path 'node_modules')) {
    npm.cmd ci
  }
  npm.cmd run build
} finally {
  Pop-Location
}
# vendor 里的裸导入靠目录联接解析（web-vendor 根没有 package.json）。
$vendorModules = Join-Path $root 'web-vendor/node_modules'
if (-not (Test-Path $vendorModules)) {
  New-Item -ItemType Junction -Path $vendorModules -Target (Join-Path $root 'web-vite/node_modules') | Out-Null
  Write-Host "已建立 web-vendor/node_modules 联接"
}

# 2) 资产清单：安装包完整性自检的判据。
Step '生成 assets-manifest.json'
node parity/build-assets-manifest.mjs

if (-not $SkipChecks) {
  Step '校验'
  node parity/check-secrets.mjs
  node parity/check-case.mjs
  node parity/check-identity.mjs
  node parity/check-local-mods.mjs
  node parity/build-assets-manifest.mjs --check
}

# 3) sidecar：`odr mcp` 要被编程助手拉起，必须与壳一起分发。
Step '构建 odr sidecar'
$profile = if ($Debug) { 'debug' } else { 'release' }
$cargoArgs = @('build', '-p', 'od-server')
if (-not $Debug) { $cargoArgs += '--release' }
& cargo.exe @cargoArgs
if ($LASTEXITCODE -ne 0) { throw 'od-server 构建失败' }

$triple = (& rustc.exe -vV | Where-Object { $_ -like 'host:*' }) -replace '^host:\s*', ''
$suffix = if ($triple -like '*windows*') { '.exe' } else { '' }
$binaryName = "odr-$triple$suffix"
New-Item -ItemType Directory -Force -Path (Join-Path $root 'crates/od-desktop/binaries') | Out-Null
Copy-Item -Force (Join-Path $root "target/$profile/odr$suffix") (Join-Path $root "crates/od-desktop/binaries/$binaryName")
Write-Host "sidecar -> crates/od-desktop/binaries/$binaryName"

# 4) 打包。
Step 'tauri build'
# 两种调用方式都支持：
#   - 仓库根 node_modules 里的预编译 CLI（npm i @tauri-apps/cli@^2，秒装）；
#   - cargo install 出来的 cargo-tauri（首次编译很慢）。
$npmCli = Join-Path $root 'node_modules/.bin/tauri.cmd'
$tauriCli = Get-Command cargo-tauri.exe -ErrorAction SilentlyContinue
if (-not (Test-Path $npmCli) -and -not $tauriCli) {
  throw '未找到 tauri CLI。二选一：npm i @tauri-apps/cli@^2（推荐） 或 cargo install tauri-cli --version "^2"'
}
Push-Location (Join-Path $root 'crates/od-desktop')
try {
  if (Test-Path $npmCli) {
    & $npmCli build
  } else {
    & cargo.exe tauri build
  }
  if ($LASTEXITCODE -ne 0) { throw 'tauri build 失败' }
} finally {
  Pop-Location
}

Write-Host "`n完成。安装包在 target/$profile/bundle/nsis/" -ForegroundColor Green
