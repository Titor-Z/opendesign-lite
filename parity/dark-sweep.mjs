// 字面量清扫：把 CSS 里「一眼就是界面语义」的裸色值换成 token。
//
// 为什么用脚本而不是手改：全仓 166 个 CSS 文件里有约 2100 个字面色值，
// 手改 5 批必然漏、且上游同步后无法重放。这份规则表就是 LM-022 ~ LM-026
// 条目里「上游同步时如何重放」的答案：同步完重跑一次即可。
//
// 安全性设计（三条，缺一条就不许 `--write`）：
//   1. **整值精确匹配**：只替换「属性的值恰好就是这一个字面量」的声明。
//      渐变、多色简写、`box-shadow`、`rgb()/hsl()` 一律不碰（留给人工）。
//   2. **按属性分类**：同一个 `#dbdbdb` 在 `background` 与 `border` 上语义不同，
//      映射表按「背景 / 文字 / 边框」三色分别定义，不做全局盲替。
//   3. **文件白名单**：品牌标记、合作方 logo、分享卡、活动海报、产物渲染区
//      整文件跳过（清单与 docs/Design/DarkMode.md §6 一致）。
//
// 用法：
//   node parity/dark-sweep.mjs            # 只报告，不写
//   node parity/dark-sweep.mjs --write    # 应用
//   node parity/dark-sweep.mjs --file <相对路径>   # 只处理一个文件
import fs from 'node:fs';
import path from 'node:path';

const ROOT = 'web-vendor/apps/web/src';

/** 整文件跳过的白名单（理由见 DarkMode.md §6）。 */
const SKIP_FILES = [
  // token 定义本身
  'styles/tokens.css',
  'styles/base.css',
  // 分享卡是导出图，必须与主题无关
  'styles/share-tokens.css',
  'styles/social-share.css',
  'components/share/',
  // 宠物位图与活动/品牌海报
  'components/pet/',
  'components/DeepSeekV4FlashCampaign',
  'components/BrandPreviewCard',
  'components/BrandReadyPrompt',
  'components/CommunityTemplatePreview',
  'components/chat/support-brand-icons',
  // 演示视图（模拟别人家的应用界面）
  'collab/CollabDemoView.module.css',
];

/** 属性 → 语义类。任何不在此表的属性一律不动。 */
const PROPERTY_CLASS = {
  background: 'surface',
  'background-color': 'surface',
  color: 'ink',
  'border-color': 'line',
  'border': 'line',
  'border-top': 'line',
  'border-right': 'line',
  'border-bottom': 'line',
  'border-left': 'line',
  'border-top-color': 'line',
  'border-right-color': 'line',
  'border-bottom-color': 'line',
  'border-left-color': 'line',
  'outline-color': 'line',
  'text-decoration-color': 'line',
};

/** 语义类 → 字面量 → token。键必须是小写 `#rrggbb` 或 `#rgb`。 */
const RULES = {
  surface: {
    '#fff': 'var(--bg)',
    '#ffffff': 'var(--bg)',
    '#fafafa': 'var(--bg-panel)',
    '#f7f7f7': 'var(--bg-panel)',
    '#f5f5f5': 'var(--bg-panel)',
    '#ededed': 'var(--bg-subtle)',
    '#dbdbdb': 'var(--bg-muted)',
  },
  ink: {
    '#202020': 'var(--text-strong)',
    '#494949': 'var(--text)',
    '#333': 'var(--text)',
    '#333333': 'var(--text)',
    '#5c5c5c': 'var(--text-muted)',
    '#666': 'var(--text-muted)',
    '#666666': 'var(--text-muted)',
    '#848484': 'var(--text-soft)',
    '#888': 'var(--text-soft)',
    '#888888': 'var(--text-soft)',
    '#999': 'var(--text-soft)',
    '#999999': 'var(--text-soft)',
    '#a3a3a3': 'var(--text-soft)',
    '#bdbdbd': 'var(--text-faint)',
    '#353535': 'var(--select-ink)',
  },
  line: {
    '#dbdbdb': 'var(--border)',
    '#e6e6e6': 'var(--border)',
    '#e4e4e6': 'var(--border)',
    '#ededed': 'var(--border-soft)',
    '#bdbdbd': 'var(--border-strong)',
    '#a3a3a3': 'var(--border-selected)',
    '#5c5c5c': 'var(--border)',
    '#d4d4d4': 'var(--border)',
    '#e5e5e5': 'var(--border)',
  },
};

const write = process.argv.includes('--write');
const onlyArg = process.argv.indexOf('--file');
const onlyFile = onlyArg === -1 ? null : process.argv[onlyArg + 1];

/** 递归收集 CSS 文件。 */
function collect(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collect(full, out);
      continue;
    }
    if (entry.name.endsWith('.css')) out.push(full);
  }
  return out;
}

/** 是否在白名单里（按相对 ROOT 的 posix 路径前缀匹配）。 */
function isSkipped(relativePath) {
  return SKIP_FILES.some((prefix) => relativePath.startsWith(prefix));
}

/**
 * 在一条声明的值里做替换。
 *
 * 只在「值恰好是一个字面量」时替换。判定用去掉空白的整值比较，
 * 这样 `background: #fff` 会命中，而 `background: linear-gradient(#fff, #000)`
 * 与 `border: 1px solid #fff` 都不会。`border` 简写是例外：它天然带
 * `1px solid` 前缀，所以单独允许「最后一段是颜色」的形态。
 */
function rewriteValue(property, rawValue) {
  const semanticClass = PROPERTY_CLASS[property];
  if (!semanticClass) return null;
  const rules = RULES[semanticClass];
  const value = rawValue.trim();
  const compact = value.toLowerCase();

  if (rules[compact]) return rules[compact];

  // `border` / `border-*` 简写：`1px solid #dbdbdb` → 保留前缀、换掉颜色。
  if (semanticClass === 'line' && /^[\d.]+px\s+(solid|dashed|dotted)\s+(#[0-9a-fA-F]{3,8})$/.test(value)) {
    const match = value.match(/^([\d.]+px\s+(?:solid|dashed|dotted)\s+)(#[0-9a-fA-F]{3,8})$/);
    if (!match) return null;
    const replacement = rules[match[2].toLowerCase()];
    return replacement ? `${match[1]}${replacement}` : null;
  }
  return null;
}

/** 处理单个文件的文本，返回 { text, changes }。 */
function sweep(text) {
  const changes = [];
  const next = text.replace(
    /(^|[;{\s])([a-z-]+)\s*:\s*([^;{}]+)(?=[;}])/gi,
    (whole, lead, property, value) => {
      const replacement = rewriteValue(property.toLowerCase(), value);
      if (!replacement) return whole;
      changes.push(`${property.trim()}: ${value.trim()} → ${replacement}`);
      return `${lead}${property}: ${replacement}`;
    },
  );
  return { text: next, changes };
}

const files = onlyFile ? [path.join(ROOT, onlyFile)] : collect(ROOT);
let touchedFiles = 0;
let totalChanges = 0;
const perFile = [];

for (const file of files) {
  const relativePath = path.relative(ROOT, file).replace(/\\/g, '/');
  if (isSkipped(relativePath)) continue;
  const original = fs.readFileSync(file, 'utf8');
  const { text, changes } = sweep(original);
  if (changes.length === 0) continue;
  touchedFiles += 1;
  totalChanges += changes.length;
  perFile.push({ file: relativePath, count: changes.length, changes });
  if (write) fs.writeFileSync(file, text, 'utf8');
}

perFile.sort((a, b) => b.count - a.count);
for (const item of perFile) {
  console.log(`${String(item.count).padStart(4)}  ${item.file}`);
  if (process.argv.includes('--verbose')) {
    for (const line of item.changes) console.log(`        ${line}`);
  }
}

console.log(
  `\n${write ? '已写入' : '待写入（加 --write 应用）'}：${touchedFiles} 个文件，共 ${totalChanges} 处`,
);
if (!write && totalChanges === 0) process.exit(0);
