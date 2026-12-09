# assets-vendor — 上游内置资产的只读副本

来源：`D:/open-design`
目录：design-systems、design-templates、skills、prompt-templates、craft

## 为什么跳过媒体

| 目录 | 上游体积 |
| --- | --- |
| design-systems | 4015 文件 / 30.9 MB |
| design-templates | 742 文件 / 36.8 MB |

体积几乎全是预览图与视频；而列表接口读的是 `manifest.json` / `DESIGN.md` / `design-tokens.json`。
所以先搬元数据，`/preview` 类端点要用的媒体以后单独按需搬（`parity/sync-assets.mjs` 里放宽 SKIP_EXT 即可）。

## 上游怎么放资产（为什么我们只建这一层）

上游把它们放在**仓库顶层的并列目录**，运行时按路径读取，没有统一的 assets 目录：

| 上游目录 | 谁读 | 可否覆盖 |
| --- | --- | --- |
| `design-systems/`、`design-templates/`、`prompt-templates/`、`skills/`、`craft/` | daemon 各路由直接读磁盘 | 有 `OD_*_ROOT` 类环境变量 |
| `plugins/registry/` | 市场播种（离线快照） | `OD_MARKETPLACE_REGISTRY_BASE_URL` 等 |
| `assets/` | 社区宠物、frames 等零散资产 | —— |

我们把它统一到 `assets-vendor/` 一个目录，是为了让「发布物不依赖上游仓库路径」：
运行时读的相对路径固定为 `assets-vendor/<域>`，同步脚本一个入口。

## 校验：内容与上游一致，不是“差不多”

```powershell
# 逐文件 SHA-256 对比（示例：design-systems）
$up = 'D:\open-design\design-systems'; $ven = 'D:\opendesign-lite\assets-vendor\design-systems'
$h = @{}; Get-ChildItem -Recurse -File $up | ForEach-Object { $h[$_.FullName.Substring($up.Length)] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash }
$diff = 0; $missing = 0
Get-ChildItem -Recurse -File $ven | ForEach-Object {
  $rel = $_.FullName.Substring($ven.Length)
  if (-not $h.ContainsKey($rel)) { $missing++; return }
  if ($h[$rel] -ne (Get-FileHash $_.FullName -Algorithm SHA256).Hash) { $diff++ }
}
"vendor-only=$missing content-differs=$diff"
```

2026-12-03 实测（design-systems）：上游 4015 文件 / 副本 3557 文件，
**content-differs = 0**，missing = 458（全是预览图与视频，按设计跳过）。

结论：列表类接口的字段差异（`designSystems[].swatches` 取值、`designTemplates` 条数、
`promptTemplates`/`skills` 计数）**不是资产不一致**，而是我们的枚举/取值代码与上游不同
（design-templates 的嵌套条目 `parent:variant`、swatches 取值顺序等），已登记为技术债。

## 社区宠物（community-pets）

上游 `assets/community-pets/<id>/{pet.json,spritesheet.webp}` 是 Codex `hatch-pet` 技能的产物，
随包发布，决定设置里「内置宠物」页能看到什么。同步方式就是整目录拷贝：

```powershell
cp.exe -r D:/open-design/assets/community-pets assets-vendor/community-pets
```

**必须同时保留 mtime**：`GET /api/codex-pets` 的 `hatchedAt` 取的就是图集 mtime，界面上按它倒序，
录制用例也比对它。拷贝后逐个 `touch.exe -r <上游文件> <副本文件>`，否则本地产物和 golden 不一致。

2026-12-03 同步：**8 个宠物 / 13 MB**，与上游逐字节相同（`cp -r` 直接拷，无转换）。

## 插件（plugins）

上游 `plugins/_official/<tier>/<id>/`（随包插件）与 `plugins/registry/<id>/open-design-marketplace.json`
（市场种子）是产品内容，必须随仓库走：

```powershell
robocopy "D:\open-design\plugins\_official" "D:\opendesign-lite\assets-vendor\plugins\_official" /E /COPY:DAT /NFL /NDL /NJH /NJS
robocopy "D:\open-design\plugins\registry" "D:\opendesign-lite\assets-vendor\plugins\registry" /E /COPY:DAT /NFL /NDL /NJH /NJS
cp.exe -p D:/open-design/data/plugin-previews/manifest.json assets-vendor/plugins/plugin-previews/manifest.json
```

**必须保时间戳**（`/COPY:DAT`）：随包扫描器用全树 sha256 判断「内容是否变更」，摘要不变就沿用旧的
`installedAt/updatedAt`，首页「最新」排序才稳定。

2026-12-03 同步：**1948 个文件 / 100 MB**；479 个 `open-design.json`，其中 478 个成为已装插件
（1 个是内部 strategy 包，被扫描器排除）。

## 红线

本目录不得手工修改；同步用 `node parity/sync-assets.mjs`（plugins / community-pets 用上面的 `robocopy /COPY:DAT`）。

本文件的裁剪策略与每一份入库资产都登记在 `docs/LocalModifications.md`：LM-008（媒体文件跳过）、
LM-009（宠物与插件资产整包入库）。
