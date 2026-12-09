# 暗色模式：配色体系与清扫判据

本文件是暗色模式的**单一技术真相源**。产品理由与「为什么偏离上游」见
`docs/Extensions.md` EXT-008；逐条代码补丁见 `docs/LocalModifications.md`（LM-016 起）；
本轮讨论见 `docs/Taolun.md` TL20261204T041144。

任何人在暗色模式下改配色，先读本文件。**判据在这里，不在个人审美里。**

---

## 1 目的与边界

**做**：让整个应用在深色环境下可用，且与上游浅色的视觉语言同源——不换气质、不换品牌。

**不做**：

- 不引入第二套色板体系（不加冷调 `zinc`/`slate`，不加 OLED 纯黑档）。
- 不改任何**现有**浅色或暗色变量值。本轮对 `tokens.css` 只有**追加**，没有修改。
- 不做「暗色下重新设计」。任何在浅色里读起来是对的规则，暗色里必须仍然对。
- 不让产物预览区参与暗色（见 §7）。

**为什么敢做**（上游不敢的原因已不成立）：上游删主题设置的理由是
「workspace surfaces have no dark tokens, so a dark app is a broken app」。
实测这句话描述的是**未完工**，不是「不可行」：`tokens.css` 的两块暗色变量完整存在，
约 80 处 CSS 暗色分支保留，`shiki` / `MentionNode` / `ConnectorLogo` / `SketchEditor` /
`TerminalViewer` 的读主题逻辑都是正确的。缺的只有两样——**几个漏定义的 token** 与
**大量写死的字面量色值**。补齐即可，不需要重新设计。

---

## 2 配色体系：方案 A（沿用上游灰阶）

### 2.1 色板

中性灰承担全部界面结构（**纯灰，无彩偏**），品牌霓虹绿只在稀疏反馈与品牌强调处出现。

| 语义 token | 浅色 | 暗色 | 说明 |
| --- | --- | --- | --- |
| `--bg` / `--bg-app` | `#ffffff` | `#202020` | 画布底 |
| `--bg-panel` / `--bg-elevated` | `#fafafa` | `#353535` | 面板 |
| `--bg-subtle` | `#ededed` | `#494949` | 次级底 |
| `--bg-muted` | `#dbdbdb` | `#5c5c5c` | 三级底 |
| `--bg-fill-tertiary` | `rgba(0,0,0,.03)` | `rgba(255,255,255,.06)` | 叠层 |
| `--bg-fill-secondary` | `rgba(0,0,0,.06)` | `rgba(255,255,255,.10)` | 叠层 |
| `--bg-fill` | `rgba(0,0,0,.12)` | `rgba(255,255,255,.16)` | 叠层 |
| `--border-soft` | `#ededed` | `#494949` | 分隔线 |
| `--border` | `#dbdbdb` | `#5c5c5c` | 常规边 |
| `--border-strong` | `#bdbdbd` | `#848484` | 强调边 |
| `--border-selected` | `#a3a3a3` | `#a3a3a3` | 选中边（两套同值） |
| `--text` | `#494949` | `#ededed` | 正文 |
| `--text-strong` | `#202020` | `#fafafa` | 标题/强调 |
| `--text-muted` | `#5c5c5c` | `#bdbdbd` | 次级正文 |
| `--text-soft` | `#848484` | `#848484` | 弱化（两套同值） |
| `--text-faint` | `#bdbdbd` | `#5c5c5c` | 极弱/占位 |
| `--glass-regular` | `rgba(250,250,250,.66)` | `rgba(53,53,53,.66)` | 磨砂层 |
| `--brand` | `#87ea5c` | `#87ea5c` | 品牌绿（**主题无关**） |
| `--brand-ink` | `#007106` | `#adf788` | 品牌文字 |
| `--brand-surface` | `#F2FFF2` | `#164111` | 品牌底 |
| `--send-ground` / `--send-ink` | `#00ff08` / `#202020` | 同左 | 发送键标记（主题无关） |
| `--upgrade-ground` / `--upgrade-ink` | `#00ff08` / `#121212` | 同左 | 升级胶囊（主题无关） |

### 2.2 本轮追加的暗色值（只追加，不动上面任何一行）

| token | 暗色值 | 为什么需要 |
| --- | --- | --- |
| `--surface-1` | `#262626` | 抬升第 1 档；现有阶梯从 `#202020` 直接跳 `#353535`（跨 21 级明度），浮层落在 `#353535` 会和面板同色、边界糊掉 |
| `--surface-2` | `#2e2e2e` | 抬升第 2 档，同上 |
| `--select-ink` | `#ededed` | 现在只有浅色的 `#353535`，深底上不可见（`.opt.is-on`、`.qf-chip-on` 等选中项字色） |

### 2.2.1 复查后**不改**的三处（原计划写了、实测多余或有害）

| 候选 | 结论 | 依据 |
| --- | --- | --- |
| 6 个 `--tag-*` | **不改** | 全仓只有 `tokens.css` 在定义它们，**零使用者**（`grep` 无任何 `var(--tag-*)` 引用）。暗色重定义零效果，要改得先让它们被用上——那是另一个话题 |
| `--tick-img` 改 mask | **不改** | 现图是「`#202020` 盘 + `#00FF08` 勾」。绿勾落在 `#202020` 底上对比度 **10.83:1**，依然清楚；而 mask + `currentColor` 会让盘与勾同色，**改变浅色外观**，违反「不改现有值」。上游注释也写明这是「深浅两套主题不用各挑勾色」的图 |
| `--selected` / `--selected-soft` | **不翻** | `--selected` 是「深盘 + 白勾」的**盘底色**（`LibraryPicker` / `LibrarySection` 的选中圆，内里是白勾）。翻成 `#ededed` 会让白勾消失。白勾在 `#353535` 盘上 12.6:1，本身已经清楚 |

### 2.3 为什么选方案 A（否决记录）

| 方案 | 内容 | 否决理由 |
| --- | --- | --- |
| **A（采用）** | 沿用上游纯灰阶 `#202020/#353535/#494949/#5c5c5c` | 与上游同源，同步时是「合入」而非「打架」；零新概念；已有近半 CSS 在消费它；成本最低 |
| B | 冷调蓝灰（shadcn `zinc` / Radix `slate`：`#0b0b0d`/`#18181b`/`#27272a`） | 要求把 2100 个 CSS 字面量里写死 `#202020`/`#353535` 的一起换，否则冷调描边落在暖灰面板上；等于顺手换一次品牌气质——这不该由「加个暗色」顺带决定 |
| C | OLED 纯黑 `#000` | `--bg-fill-*` 那套「白色叠层」在纯黑上全部偏亮，玻璃材质失效；成本不低而收益只有省电。留作扩展位（`data-contrast="oled"`），首版不做 |

---

## 3 三个开关（设置 → 通用 → 外观）

| 开关 | 配置字段 | 默认 | 语义 |
| --- | --- | --- | --- |
| 主题 | `theme: 'system' \| 'light' \| 'dark'` | `system` | 三态。`system` 走 `matchMedia('(prefers-color-scheme: dark)')`，系统切换即时跟随，不需要刷新 |
| 强调色自动适配暗色 | `accentAutoAdapt: boolean` | `true` | 开：用户选色的对比度不足 4.5:1 时，保持 HSL 的 H/S、只步进 L 到刚好达标。关：原样使用，面板给一行警示文案 |
| 使用默认配色 | `useDefaultAccent: boolean` | `true` | 开：忽略 `config.accentColor`，锁 `#353535` 走派生（暗色下自然得 `#ededed`），色板收起。关：展开 9 个色块可选 |

**「生效主题」是派生值，不是配置值**：`resolveEffectiveTheme(theme)` → `'light' | 'dark'`。
所有 CSS 分支只认 `html[data-theme]`（已解析成的两态），**不出现三态**。

---

## 4 两条硬规则

### 规则 1：暗色下用「底色变浅」表达抬升，不用阴影

浅色靠 `--shadow-*`（黑色半透明）建立层级，因为白底上的阴影读作「浮起来」。
暗色下同样的阴影几乎不可见（黑叠黑），层级必须改由**底色阶梯 + 描边**承担：

```
surface-0  #202020   画布
surface-1  #262626   卡片、列表项
surface-2  #2e2e2e   内嵌面板、代码块
surface-3  #353535   = --bg-panel，浮层/弹窗/菜单
```

浅色里不需要这套（`#fff → #fafafa → #ededed` 已有足够跨度），所以 `--surface-1/2`
**只在暗色块里定义**。浅色引用它的地方用 `var(--bg-panel)` / `var(--bg-elevated)` 即可。

判断一个浮层用哪一档：**它压住的东西是什么底色？**压 surface-0 用 surface-3，
压 surface-3 就该考虑加 `--border` 而不是继续变浅（再浅就糊了）。

### 规则 2：半透明叠层必须写成 `color-mix`，禁止写死白/黑

```css
/* 禁止 */  background: rgba(255, 255, 255, 0.06);
/* 必须 */  background: color-mix(in srgb, var(--text-strong) 6%, transparent);
```

理由：写死 `rgba(255,255,255,x)` 的规则在浅色主题下等于「几乎透明」，在暗色下才有意义；
反过来写死 `rgba(0,0,0,x)` 则在暗色下失效。`color-mix` 配 `var(--text-strong)` 在
浅色（`#202020`）与暗色（`#fafafa`）下自动取到正确方向。

**例外**：`--glass-edge-highlight` 这类「玻璃边缘高光」是有意只取白色方向的，
浅色值 `#fff 65%`、暗色值 `#fff 14%`（已存在），属于 §6 白名单。

---

## 5 色值改造判定流程

遇到一个色值，按顺序问三个问题，第一条命中即停：

1. **它是品牌标记吗？**（发送键 `#00ff08`+`#202020`、升级胶囊、宠物 spritesheet、
   合作方 logo、活动海报、分享卡）→ **不动**。这些是「图形资产」，两种主题下必须同一个样子，
   否则品牌识别被破坏。
2. **它属于用户内容渲染区吗？**（`.artifact*`、预览 iframe、画布、白板元素本身）
   → **不动**，并按 §7 在外层加 `color-scheme: light` 隔离。
3. **它是界面语义吗？**（底色、边线、文字、状态色、浮层、图标 fill）
   → **落 token**：能对上现有 token 的直接换；对不上的先看是不是「上面几档之一」；
   确实需要新 token 时先在 §2.2 登记再动手，不许在组件里就地造一个 `--my-thing`。

### 常见替换模式

| 原写法 | 换成 | 场景 |
| --- | --- | --- |
| `background: #fff` | `background: var(--bg)` 或 `var(--bg-elevated)` | 面板底 |
| `background: #FAFAFA` / `#fafafa` | `var(--bg-panel)` | 卡片底 |
| `border: 1px solid #E6E6E6` | `border: 1px solid var(--border)` | 常规边 |
| `color: #333333` | `color: var(--text)` | 正文 |
| `color: #888888` | `color: var(--text-soft)` | 次要文字 |
| `background: rgba(255,255,255,.66)` | `var(--glass-regular)` | 磨砂层 |
| `box-shadow: 0 1px 0 #fff inset` | `box-shadow: var(--shadow-xs)` 或改用 `--glass-edge-highlight` | 内高光 |
| `fill="#202020"`（SVG） | `fill="currentColor"` + 父级 `color: var(--text-strong)` | 图标 |
| `background: linear-gradient(#fff, #fafafa)` | `linear-gradient(var(--bg), var(--bg-panel))` | 渐变 |
| `color: #1d4ed8`（链接蓝） | `var(--blue)` | 语义蓝 |
| `background: #20a464`（成功点） | `var(--green)` | 语义绿 |

---

## 6 白名单：允许保留字面量的地方

`parity/check-dark.mjs` 按「文件 + 正则片段」比对，超出白名单即失败。白名单当前包含：

| 范围 | 理由 |
| --- | --- |
| `styles/tokens.css` | token 定义本身 |
| `styles/share-tokens.css`、`styles/social-share.css` | 分享卡是导出图，必须与主题无关 |
| `components/pet/**` | 宠物 spritesheet 是位图资产 |
| `components/**/*Campaign*`、`BrandPreviewCard`、`BrandReadyPrompt` | 活动/品牌海报 |
| `components/chat/support-brand-icons.tsx`、`ConnectorLogo` 的品牌色表 | 合作方品牌色 |
| `collab/CollabDemoView.module.css` | 演示视图，模拟他人应用界面 |
| `styles/viewer/core.css` 的 `.artifact-*` 段 | 产物渲染区（§7） |
| SVG 文件与 `url("data:image/svg+xml;base64,…")` | 图形资产 |

新增白名单条目**必须在本表加一行并写明理由**，然后同步改脚本里的常量。
「我觉得这个改起来麻烦」不是理由。

---

## 7 产物预览区：首版不参与暗色

**决定**：产物 HTML 预览（`.preview-frame-clip` / `.comment-frame-clip` / 预览 iframe）
显式 `color-scheme: light`，底布针死为 `#ffffff`（不跟 `--bg` 翻）。

**理由**：产物是**用户自己的设计稿**。设计稿的配色判断依赖一个稳定的中性背景；
如果应用主题一变、预览背景跟着变，用户会误判自己选的底色（例如他选了 `#fafafa`
的卡片，在暗色应用里看起来是灰的）。这属于「工具不该干扰被观察对象」。

**白板（excalidraw）不在此列**：它是工具画布而非产物预览，主题已经传给
`<Excalidraw theme>`，笔画的默认色也会跟着翻（`sketch-colors.ts` 的
`readDefaultSketchToolColor`）。画布变暗是绘图工具的常规行为，不构成误判。

**代价与后续**：暗色应用里出现一块亮色预览区，观感上是割裂的。后续若要支持，
正确做法不是给产物套主题，而是**给预览容器一个独立 `data-theme` 作用域的 sandbox**，
让产物可以选择「跟随应用 / 固定亮 / 固定暗」。首版不做，登记在 EXT-008。

---

## 8 已知偏差基线（校验脚本必须知道的）

实测 WCAG 对比度后发现的**上游既存问题**：浅色主题的语义色药丸**本来就低于 AA**。

| 组合 | 浅色对比度 | 暗色对比度 | 判定 |
| --- | --- | --- | --- |
| `--green` on `--green-bg` | **2.97** ✗ | 4.97 ✓ | 上游浅色已不达标 |
| `--blue` on `--blue-bg` | **4.04** ✗ | 6.07 ✓ | 同上 |
| `--red` on `--red-bg` | **3.63** ✗ | 5.44 ✓ | 同上 |
| `--amber` on `--amber-bg` | **2.57** ✗ | 10.47 ✓ | 同上 |
| `--text` on `--bg` | 9.00 ✓ | 13.92 ✓ | 达标 |
| `--text-muted` on `--bg` | 6.69 ✓ | 8.67 ✓ | 达标 |
| `--text-soft` on `--bg` | **3.74** ✗ | 4.36 ✗ | 两套都不达 4.5，只达 3:1 大字线 |
| `--text-faint` on `--bg` | 1.88 ✗ | 2.44 ✗ | 占位符专用，不承正文 |
| `--brand` on `--bg` | **1.50** ✗ | 10.83 ✓ | 浅色下绿只能当底色，不能当文字 |
| `--brand-ink` on `--brand-surface` | 6.05 ✓ | 9.14 ✓ | 达标 |
| `--border` on `--bg` | 1.38 | 2.44 | 分隔线，不承信息 |

**因此 `check-dark.mjs` 的对比度断言不写成「一律 4.5:1」**，而写成三条：

1. **正文对**（`--text` / `--text-strong` / `--text-muted` 对 `--bg` / `--bg-panel`）必须 ≥ 4.5:1，两套主题都查；
2. **语义色药丸对**（`--green|blue|red|amber` 对各自 `--*-bg`）**暗色不得差于浅色**，
   且暗色应 ≥ 4.5:1。上游浅色不达标本轮**不修**（修它等于改浅色视觉，超出「加暗色」的范围），
   只在脚本里把基线记成常量，防止暗色新值比浅色更差；
3. **文字/边线对**（`--text-soft` / `--text-faint` / `--border*`）只断言 ≥ 3:1 或「不承正文」标记，
   与浅色基线逐项比对。

这样脚本第一天就是绿的（基线即现状），且能挡住「后来的改动把暗色做得比浅色更差」。

---

## 9 字面量清扫

### 9.1 已落地：规则化清扫（LM-022）

原计划按「用户一天里看到的时间」分 5 批人工清扫。实际执行时改成了**规则化脚本**
（`parity/dark-sweep.mjs`）——理由：分 5 批手改，每批都会漏、且上游同步后无法重放；
而「属性 + 整值」的映射是机械的，适合写成可重跑的规则表。

脚本的安全边界（三条，缺一条就不许 `--write`）：

1. **整值精确匹配**：只换「属性的值恰好就是这一个字面量」的声明。渐变、多色简写、
   `box-shadow`、`rgba()/hsl()` 一律不碰；
2. **按属性分类**：同一个 `#dbdbdb` 在 `background` 与 `border` 上语义不同，
   映射表分「背景 / 文字 / 边框」三类，不做全局盲替；
3. **文件白名单**：§6 里的品牌标记、海报、分享卡、产物渲染区整文件跳过。

首轮结果：**40 个文件 / 174 处**。跑法：`node parity/dark-sweep.mjs --write`（幂等），
`--verbose` 列出每一处换成了什么，`--file <路径>` 只处理单文件。

### 9.2 未清扫项（已登记为棘轮，只许下降）

`parity/check-dark.mjs` 把每个 CSS 文件的裸色值数量记进 `parity/dark-baseline.json`，
**回升即失败**。当前剩余约 2263 处，集中在三类「机器不敢替换」的地方：

| 类别 | 为什么机器不换 | 人工怎么处理 |
| --- | --- | --- |
| `box-shadow` 序列 | 一条声明里有阴影颜色、模糊、偏移多个数值，还带内发光；映射不到单一 token | 按 §4 规则 1 改成「底色阶梯 + 描边」，或在暗色块里重定义阴影 |
| `rgba(255,255,255,x)` 叠层 | 直接把白换成 `var(--text-strong)` 会**改变浅色外观**（从变亮变成变暗） | 逐个判断意图：玻璃/高光是白色方向（进 §6 白名单），扫光/叠加则改成 `color-mix` |
| 单色品牌/状态色（`#2da44e`、`#1f9d55`、`#2563eb` …） | 不在 12 个语义 token 里，且部分是有意的浅色绿/蓝（语义色药丸） | 先归到 `--green` / `--blue` / `--red` / `--amber` 四族；归不进去的先留 |

棘轮的意义：不要求一次清完，但**任何新增的裸色值都会当场报错**，剩余量只减不增。

### 9.3 `*.tsx` 内联色：本轮**未执行**（已登记，留作后续）

`*.tsx` 里的内联色约 930 处，不能跟 CSS 一起用规则脚本扫：它们大多是 SVG 路径数据、
品牌 logo、状态图标配色，换错了是「图标变一团黑」而不是「背景变深」，必须逐个看。
本轮只完成 CSS 侧（LM-022），TSX 侧登记为后续项。

分类名单（不在本轮范围，但已定好，避免下次重新判一遍）：

- **不动**（主题无关资产）：`support-brand-icons.tsx`、`pet/pets.ts`、
  `CommunityTemplatePreview.tsx`、`DeepSeekV4FlashCampaign.tsx`、`BrandPreviewCard`、
  `BrandReadyPrompt`（同 §6 白名单）。
- **待改**（界面语义色，共 53 处）：
  `FileTypeIcon.tsx`（19）、`LibraryAssetMeta.tsx`（10）、`ProjectRunStatusIcon.tsx`（7）、
  `EditorIcon.tsx`（5）、`Icon.tsx`（3）、`collab/FileSyncBadge.tsx`（3）、
  `SiriOrb.tsx`（2）、`sketch-model.ts`（2）、`AgentIcon.tsx`（1）、`MatrixLoader.tsx`（1）。
  改法：`fill="#xxxxxx"` 一律改 `currentColor` + 父级 `color: var(...)`；
  颜色数组类（`sketch-model.ts`）改查 `currentEffectiveTheme()` 后分流。

**为什么先不做**：这批改动没有自动化验收手段（棘轮只统计 CSS），每处都需要在两套主题下
用眼看图标是否仍然可辨。硬做等于把「没验证的视觉改动」揉进本轮。

---

## 10 验收清单

### 10.1 自动（已接入，提交前必跑）

```powershell
node parity/check-dark.mjs          # 双块同构 + 字面量棘轮 + 对比度矩阵 + 首帧同源
node parity/check-local-mods.mjs    # 台账 ↔ 标记 ↔ 实际差异
node parity/check-identity.mjs      # 身份一致（不受影响，确认无连带）
node parity/appearance-i18n.mjs --check   # 外观 i18n 键齐全（19 语言 + Dict）
```

当前基线：暗色变量 55 个 / 裸色值 2263 个（棘轮）/ 对比度 19 组 / 首帧同源 142 项，
台账 26 条 / 标记 17 组 / 实际差异 82 个。

### 10.2 人工（待执行）

首页 / 项目列表 / 聊天（含代码块与工具卡）/ 工作区（文件树 + 预览）/ 设置（通用）/
插件市场 / 白板 / 弹窗（InviteDialog）/ 产物预览。

判据：无浅色残留、无黑底黑字、无边框消失、无「浮层与面板同色」。

**专项**：

1. 系统改为深色 → 页面立即跟随，**不刷新**；
2. 主题切暗后，当前强调色仍然可辨；
3. `accentAutoAdapt` 关掉后选 `#353535` → 变成黑底黑字（**预期行为**，用于确认开关真接线）；
4. 刷新页面无 FOUC（首帧色 = 挂载后色）；
5. `prefers-color-scheme` 变化时 `shiki` 代码块按新主题重绘。

---

## 11 附带发现（不在本轮范围，已登记为技术债）

清查暗色缺口时发现一批**已存在但未定义**的 token。它们目前是「死 `var()`」：
声明里的 `background: var(--surface)` 因变量未定义而整条失效，元素退回透明或继承色。
这在上游就已经如此，与暗色无关。

| 死 token | 引用位置 | 现状 |
| --- | --- | --- |
| `--surface` | `viewer/library.css`（2 处）、`FileWorkspace.tsx` 的内联 `<style>` | 无背景，靠父级底透出 |
| `--surface-strong` | `styles/viewer/memory.css` | 同上 |
| `--surface-subtle` | `MemorySection.tsx` 内联样式 | 同上 |
| `--surface-hover` | `KitErrorBoundary.module.css` | 同上 |
| `--tag-prototype-ink` 等 6 个 `--tag-*` | **零引用** | 定义在 `tokens.css` 但没有任何使用者 |

**本轮不动它们的理由**：给这些变量补值会**突然激活**一批现在失效的声明，
等于在「加暗色」的名义下悄悄改了浅色外观——这是两类不同的改动，不能混在一起做。
另外 `--surface-*` 这批名字与 §4 的抬升阶梯**语义重叠**（前者意图是「透明叠层」，
后者是「不透明抬升底色」），补值前得先统一命名，否则会写出两套同名的不同东西。

**建议的后续 TD**：要么删掉这些死声明，要么给它们补值并补上暗色对应值，二选一，
不要继续挂在「定义了但没人用 / 用了但没定义」的中间状态。

`--tag-*` 六个 token 同类：要么在 `.design-card-tag.tag-*` 上真正接上，要么整组删掉。
