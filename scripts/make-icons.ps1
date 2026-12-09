# 生成 `crates/od-desktop/icons/_raw/*.png`（从 `web-vite/dist/app-icon.png` 缩图）。
#
# 为什么用 System.Drawing 而不是 Node 图像库：本机没有安装 sharp/jimp，
# 而 .NET 的 GDI+ 缩图质量足够，且 Windows 自带，不引入依赖。
# 组装 ICO/ICNS 的部分在 `parity/make-icons.mjs`（纯字节拼装，跨平台）。
#
# 用法：powershell -File scripts/make-icons.ps1

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'web-vite/dist/app-icon.png'
$icons = Join-Path $root 'crates/od-desktop/icons'
$raw = Join-Path $icons '_raw'
New-Item -ItemType Directory -Force -Path $icons, $raw | Out-Null

if (-not (Test-Path $source)) {
  throw "找不到源图标：$source（先跑 cd web-vite && npm run build）"
}

$image = [System.Drawing.Image]::FromFile($source)
try {
  foreach ($size in 16, 24, 32, 48, 64, 128, 256, 512, 1024) {
    $bitmap = New-Object System.Drawing.Bitmap $size, $size
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $graphics.DrawImage($image, 0, 0, $size, $size)
    $bitmap.Save((Join-Path $raw "$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $bitmap.Dispose()
  }
} finally {
  $image.Dispose()
}

Write-Host "[icons] 已生成缩图：$raw"
