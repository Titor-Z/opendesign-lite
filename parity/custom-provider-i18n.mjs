// 把「自定义提供方」的 i18n 键写进所有语言文件与 Dict 类型声明（可反复跑）。
//
// 为什么需要脚本而不是手改：
//   1. `i18n/types.ts` 的 `Dict` 是**强类型**接口，19 个语言字典都标注为 `Dict`，
//      少一个文件就 TS 报错，手改 19 处容易漏；
//   2. 上游同步会覆盖 `i18n/**`，我们的键会整体消失。这个脚本是幂等的，
//      同步完重跑一次就能恢复——这就是 LM-029 条目里「如何重放」的答案。
//
// 语言策略与 `parity/appearance-i18n.mjs` 一致：只有 zh-CN 用中文，其余 18 个
// 先用英文占位（`t()` 的兜底逻辑是 `dict[key] ?? en[key] ?? key`）。
//
// 用法：node parity/custom-provider-i18n.mjs [--check]
//   --check  只检查是否齐全，不写文件（退出码非零表示缺键）
import fs from 'node:fs';
import path from 'node:path';

const ROOT = 'web-vendor/apps/web/src/i18n';
const DICT_FILE = path.join(ROOT, 'types.ts');
const LOCALES_DIR = path.join(ROOT, 'locales');

/**
 * 新增键表。顺序即插入顺序：标题 → 列表 → 表单 → 校验提示。
 * `zh` 与 `en` 必填；其余语言回落到 `en`。
 */
const KEYS = [
  {
    key: 'settings.customProvidersTitle',
    en: 'Custom providers',
    zh: '自定义提供方',
  },
  {
    key: 'settings.customProvidersHint',
    en: 'Add your own gateway, proxy, or self-hosted endpoint. Picking one fills in its URL, key, and models.',
    zh: '添加你自己的网关、代理或自建地址。选中后会自动填好地址、密钥与模型。',
  },
  {
    key: 'settings.customProvidersManage',
    en: 'Manage custom providers',
    zh: '管理自定义提供方',
  },
  {
    key: 'settings.customProvidersAdd',
    en: 'Add custom provider',
    zh: '添加自定义提供方',
  },
  {
    key: 'settings.customProvidersEmpty',
    en: 'No custom providers yet. Add one and it shows up in the provider list.',
    zh: '还没有自定义提供方。添加一个之后就能在厂商下拉里选到它。',
  },
  {
    key: 'settings.customProviderEdit',
    en: 'Edit',
    zh: '编辑',
  },
  {
    key: 'settings.customProviderDelete',
    en: 'Delete',
    zh: '删除',
  },
  {
    key: 'settings.customProviderName',
    en: 'Name',
    zh: '名称',
  },
  {
    key: 'settings.customProviderNamePlaceholder',
    en: 'e.g. My self-hosted gateway',
    zh: '例如：我的自建网关',
  },
  {
    key: 'settings.customProviderProtocol',
    en: 'Protocol',
    zh: '协议',
  },
  {
    key: 'settings.customProviderModels',
    en: 'Models',
    zh: '模型',
  },
  {
    key: 'settings.customProviderModelsHint',
    en: 'One model id per line. The first one becomes the default.',
    zh: '每行一个模型 id。第一项作为默认模型。',
  },
  {
    key: 'settings.customProviderApiKeyOptional',
    en: 'API key (optional)',
    zh: 'API Key（可选）',
  },
  {
    key: 'settings.customProviderApiKeyHint',
    en: 'Stored with this provider and filled in automatically when you pick it.',
    zh: '跟这条厂商一起保存，选中它时自动带入。',
  },
  {
    key: 'settings.customProviderSave',
    en: 'Save',
    zh: '保存',
  },
  {
    key: 'settings.customProviderInvalidName',
    en: 'Enter a name.',
    zh: '请填写名称。',
  },
  {
    key: 'settings.customProviderInvalidUrl',
    en: 'Enter a Base URL that starts with http:// or https://.',
    zh: '请填写以 http:// 或 https:// 开头的 Base URL。',
  },
  {
    key: 'onboarding.customProviderAdd',
    en: 'Provider not listed? Add a custom one',
    zh: '没有你的厂商？添加自定义提供方',
  },
];

const checkOnly = process.argv.includes('--check');
const problems = [];

/** 转义成 TS 字符串字面量内容（只需要处理反斜杠与单引号）。 */
function escapeText(text) {
  return text.replace(/\\/g, '\\\\').replace(/'/g, "\\'");
}

/** 该文件用单引号还是双引号写键：按行首引号的**多数**判定。 */
function quoteOf(fileText) {
  const lines = fileText.split('\n');
  let single = 0;
  let double = 0;
  for (const line of lines) {
    if (/^\s*'[\w.]+':/.test(line)) single += 1;
    else if (/^\s*"[\w.]+":/.test(line)) double += 1;
  }
  return double > single ? '"' : "'";
}

/** 判断某个键是否已存在于文件里（两种引号都认）。 */
function hasKey(fileText, key) {
  return fileText.includes(`'${key}':`) || fileText.includes(`"${key}":`);
}

/** 在「最后一行是收尾括号」的文件里插入行。 */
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
  const missing = KEYS.filter((entry) => !hasKey(text, entry.key));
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
    const missing = KEYS.filter((entry) => !hasKey(text, entry.key));
    if (missing.length === 0) continue;
    if (checkOnly) {
      problems.push(`${fileName} 缺 ${missing.length} 个键`);
      continue;
    }
    const quote = quoteOf(text);
    const lines = missing.map((entry) => {
      const value = isChinese ? entry.zh : entry.en;
      const escaped = quote === '"'
        ? value.replace(/\\/g, '\\\\').replace(/"/g, '\\"')
        : escapeText(value);
      return `  ${quote}${entry.key}${quote}: ${quote}${escaped}${quote},`;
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

const localeCount = fs.readdirSync(LOCALES_DIR).filter((name) => name.endsWith('.ts')).length;
if (problems.length > 0) {
  console.error('自定义提供方 i18n 键不齐全：');
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}
if (checkOnly) {
  console.log(`自定义提供方 i18n 键齐全（${KEYS.length} 键 × ${localeCount} 语言 + Dict）`);
} else {
  console.log(
    `自定义提供方 i18n 键写入完成：types.ts ${dictPatched} 键，语言文件 ${localesPatched} 个（${KEYS.length} 键）`,
  );
}
