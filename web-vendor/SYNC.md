# web-vendor — 上游前端的**只读副本**

## 这是什么

`D:/open-design`（OpenDesign v0.27.3）的**原样副本**，为了让本仓库自包含：
上游目录删掉、移走、换机器，这里都能独立构建。

## 目录布局：必须与上游同层级

```
web-vendor/
  apps/web/src        ← 上游 apps/web/src
  apps/web/public     ← 上游 apps/web/public
  packages/*/src      ← 上游 packages/*/src（全部 17 个包）
  LICENSE
```

**为什么要保留 `apps/web` 这一层**：上游 `src/index.css` 里有
`@import '../../../packages/components/src/styles.css'`。上游文件在
`apps/web/src/`（距仓库根 3 层），我们的副本若放在 `web/src/`（4 层），
这条相对导入就会指到仓库外，构建直接失败。层级对齐是**省事的唯一办法**。

## 来源

| 项 | 值 |
| --- | --- |
| 上游仓库 | `D:/open-design`（只读参照） |
| 版本 | `0.27.3` |
| commit | `556ccc524a` |
| 复制日期 | 2026-12-02 |
| 许可证 | 同目录 `LICENSE`（随上游） |

## 红线

1. **本目录下任何文件不得手工修改。** 改了就等于丢掉上游来源，以后再同步会冲突。
2. 所有适配都在 `web-vite/`（Vite 入口、别名、构建配置）里做。
3. 确需改上游代码才能跑通的，先记进 `rust/SURFACE.md` 并说明原因，再讨论。
4. `.gitattributes` 把 `web-vendor/**` 标了 `-text`：这是逐字节副本，不做任何换行转换。
5. `web-vendor/node_modules` 是指向 `web-vite/node_modules` 的目录联接（junction），
   只为了让副本里的裸导入能向上解析到依赖；**不入库**。

## 怎么同步

```powershell
# 只预览差异
node parity/sync-web.mjs --from D:/open-design --dry-run
# 真正覆盖
node parity/sync-web.mjs --from D:/open-design
```

## 构建（`web-vite`）

```powershell
cd web-vite
npm install            # 注意：pnpm 12 会拦截 esbuild 的 build script，用 npm
npx vite build         # 首次约 14 分钟（3825 个模块），产出 dist/ 约 37MB
node ../parity/check-dist.mjs   # 资源完整性 + 体积体检
```
