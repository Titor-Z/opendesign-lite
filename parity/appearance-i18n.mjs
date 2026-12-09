// 把「外观」相关的 i18n 键写进所有语言文件与 Dict 类型声明。
//
// 为什么需要脚本而不是手改：
//   1. `i18n/types.ts` 的 `Dict` 是**强类型**接口，19 个语言字典都标注为 `Dict`，
//      少一个文件就 TS 报错，手改 19 处容易漏；
//   2. 上游同步会覆盖 `i18n/**`，我们的键会整体消失。这个脚本是幂等的，
//      同步完重跑一次就能恢复——这就是 LM-028 条目里「如何重放」的答案。
//
// 语言策略与 `parity/brand-rewrite.mjs` 一致：只有 zh-CN 用中文，其余 18 个
// 先用英文占位（`t()` 的兜底逻辑是 `dict[key] ?? en[key] ?? key`，所以在
// 18 个语言里显示英文与「缺键回落 en」的效果相同，写成显式键只是为了让 Dict 有值）。
//
// 用法：node parity/appearance-i18n.mjs [--check]
//   --check  只检查是否齐全，不写文件（退出码非零表示缺键）
import fs from 'node:fs';
import path from 'node:path';

const ROOT = 'web-vendor/apps/web/src/i18n';
const DICT_FILE = path.join(ROOT, 'types.ts');
const LOCALES_DIR = path.join(ROOT, 'locales');

/**
 * 新增键表。顺序即插入顺序，保持「标题 → 主题 → 开关 → 色板」的阅读顺序。
 * `zh` 与 `en` 必填；其余语言回落到 `en`。
 */
const KEYS = [
  {
    key: 'settings.appearanceTitle',
    en: 'Appearance',
    zh: '外观',
  },
  {
    key: 'settings.appearanceHint',
    en: 'Theme and accent color. Applied immediately.',
    zh: '主题与强调色，选完立即生效。',
  },
  {
    key: 'settings.theme',
    en: 'Theme',
    zh: '主题',
  },
  {
    key: 'settings.themeSystem',
    en: 'Follow system',
    zh: '跟随系统',
  },
  {
    key: 'settings.themeLight',
    en: 'Light',
    zh: '浅色',
  },
  {
    key: 'settings.themeDark',
    en: 'Dark',
    zh: '深色',
  },
  {
    key: 'settings.appearancePreview',
    en: 'Preview',
    zh: '预览',
  },
  {
    key: 'settings.accentPalette',
    en: 'Accent color',
    zh: '强调色',
  },
  {
    key: 'settings.useDefaultAccent',
    en: 'Use the default palette',
    zh: '使用默认配色',
  },
  {
    key: 'settings.useDefaultAccentHint',
    en: 'Turn this off to pick a custom accent color.',
    zh: '关闭后可以自选强调色。',
  },
  {
    key: 'settings.accentAutoAdapt',
    en: 'Adapt the accent in dark mode',
    zh: '强调色自动适配暗色',
  },
  {
    key: 'settings.accentAutoAdaptHint',
    en: 'Nudges the accent until text that uses it stays readable on the current background.',
    zh: '对比度不足时自动提亮或压暗，保证用它着色的文字看得清。',
  },
  {
    key: 'settings.accentLowContrast',
    en: 'This accent is hard to read on the current theme.',
    zh: '当前强调色在这个主题下对比度不足，可能看不清。',
  },
];

const checkOnly = process.argv.includes('--check');
const problems = [];

/** 转义成 TS 字符串字面量内容（只需要处理反斜杠与单引号）。 */
function escapeText(text) {
  return text.replace(/\\/g, '\\\\').replace(/'/g, "\\'");
}

/** 在 Dart 风格的「最后一行是收尾括号」文件里插入行。 */
function insertBeforeClosing(fileText, lines, closingPattern) {
  const match = fileText.match(closingPattern);
  if (!match || match.index === undefined) return null;
  const beforeClosing = fileText.slice(0, match.index);
  // 源文件末行可能没有换行符，直接拼会把新键粘到上一行末尾。
  const head = beforeClosing.endsWith('\n') ? beforeClosing : `${beforeClosing}\n`;
  return `${head}${lines.join('\n')}${fileText.slice(match.index)}`;
}

/** 处理 types.ts：补 `'key': string;` 声明。 */
function patchDictType() {
  const text = fs.readFileSync(DICT_FILE, 'utf8');
  const missing = KEYS.filter((entry) => !text.includes(`'${entry.key}': string;`));
  if (missing.length === 0) return 0;
  if (checkOnly) {
    problems.push(`types.ts 缺 ${missing.length} 个键：${missing.map((m) => m.key).join(', ')}`);
    return missing.length;
  }
  const lines = missing.map((entry) => `  '${entry.key}': string;`);
  const next = insertBeforeClosing(text, lines, /\n\}\s*$/);
  if (next === null) throw new Error('types.ts 结尾不是预期的 `}`');
  fs.writeFileSync(DICT_FILE, next, 'utf8');
  return missing.length;
}

/** 处理所有语言文件：补 `'key': '文案',`。 */
function patchLocales() {
  const files = fs.readdirSync(LOCALES_DIR).filter((name) => name.endsWith('.ts'));
  let patched = 0;
  for (const fileName of files) {
    const full = path.join(LOCALES_DIR, fileName);
    const isChinese = fileName === 'zh-CN.ts';
    const text = fs.readFileSync(full, 'utf8');
    const missing = KEYS.filter((entry) => !text.includes(`'${entry.key}':`));
    if (missing.length === 0) continue;
    if (checkOnly) {
      problems.push(`${fileName} 缺 ${missing.length} 个键`);
      continue;
    }
    const lines = missing.map((entry) => {
      const value = isChinese ? entry.zh : entry.en;
      return `  '${entry.key}': '${escapeText(value)}',`;
    });
    const next = insertBeforeClosing(text, lines, /\n\};\s*$/);
    if (next === null) throw new Error(`${fileName} 结尾不是预期的 \`};\``);
    fs.writeFileSync(full, next, 'utf8');
    patched += 1;
  }
  return patched;
}

const dictPatched = patchDictType();
const localesPatched = patchLocales();

if (problems.length > 0) {
  console.error('外观 i18n 键不齐全：');
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}
if (checkOnly) {
  console.log(`外观 i18n 键齐全（${KEYS.length} 键 × ${fs.readdirSync(LOCALES_DIR).filter((n) => n.endsWith('.ts')).length} 语言 + Dict）`);
} else {
  console.log(
    `外观 i18n 键写入完成：types.ts ${dictPatched} 键，语言文件 ${localesPatched} 个（${KEYS.length} 键）`,
  );
}
