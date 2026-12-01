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

## 红线

本目录不得手工修改；同步用 `node parity/sync-assets.mjs`。
