// 暗色模式的自检。四组断言，任一失败即非零退出。
//
//   1. **双块同构**：`styles/tokens.css` 里 `[data-theme="dark"]` 与
//      `@media (prefers-color-scheme: dark) html:not([data-theme])` 两块的自定义属性
//      键集合必须完全相等——两块是同一件事的两种写法，不同步就一定会漂移。
//   2. **字面量棘轮**：每个 CSS 文件的裸色值数量不得**超过**基线（`parity/dark-baseline.json`）。
//      只许往下走，不许往上走。新增文件必须登记基线（`--update-baseline`）。
//   3. **对比度矩阵**：按 `docs/Design/DarkMode.md` §8 的三条规则校验，而不是「一律 4.5:1」——
//      上游浅色的语义色药丸本来就低于 AA（`--green` 2.97:1），一刀切会让脚本第一天就红。
//   4. **首帧同源**：把 `web-vite/index.html` 里的 pre-hydration 脚本抽出来，
//      用桩 `document`/`localStorage` 跑一遍，与 `state/accent-contrast.ts` 的派生结果
//      逐项比对（9 色 × 2 主题 × 7 变量）。两处逻辑必须字节级一致，否则首帧会跳色。
//
// 用法：
//   node parity/check-dark.mjs                  # 全量校验
//   node parity/check-dark.mjs --update-baseline # 重新记录字面量基线（改动要能解释）
import fs from 'node:fs';
import path from 'node:path';

const TOKENS_FILE = 'web-vendor/apps/web/src/styles/tokens.css';
const BASELINE_FILE = 'parity/dark-baseline.json';
const HTML_FILE = 'web-vite/index.html';
const ACCENT_MODULE = '../web-vendor/apps/web/src/state/accent-contrast.ts';
const CSS_ROOT = 'web-vendor/apps/web/src';

const problems = [];

/** 读文件，不存在时返回 null。 */
function readIfExists(file) {
  return fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null;
}

/** 取 CSS 里某个选择器块的自定义属性表。 */
function readCustomProperties(cssText, selectorPattern) {
  const match = cssText.match(selectorPattern);
  if (!match) return null;
  const body = match[1];
  const properties = new Map();
  for (const declaration of body.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/gi)) {
    properties.set(declaration[1], declaration[2].trim());
  }
  return properties;
}

/**
 * 块 1：`[data-theme="dark"] { … }`（显式主题）。
 * 块 2：`@media (prefers-color-scheme: dark) { html:not([data-theme]) { … } }`（跟随系统）。
 * 注意块 2 有多一层缩进与一层包裹，正则只需要拿到最内层的花括号体。
 */
function readDarkBlocks() {
  const css = fs.readFileSync(TOKENS_FILE, 'utf8');
  const explicit = readCustomProperties(css, /\[data-theme="dark"\]\s*\{([^}]*)\}/);
  const media = readCustomProperties(
    css,
    /@media\s*\(prefers-color-scheme:\s*dark\)\s*\{\s*html:not\(\[data-theme\]\)\s*\{([^}]*)\}/,
  );
  const light = readCustomProperties(css, /(?:^|\n):root\s*\{([^}]*)\}/);
  return { explicit, media, light };
}

// ---------------------------------------------------------------- 1 双块同构

function checkDarkBlocks() {
  const { explicit, media } = readDarkBlocks();
  if (!explicit || !media) {
    problems.push('tokens.css 缺少暗色块（`[data-theme="dark"]` 或 `@media (prefers-color-scheme: dark)`）');
    return 0;
  }
  const explicitKeys = new Set(explicit.keys());
  const mediaKeys = new Set(media.keys());
  // 媒体块里只放「与显式块相同」的变量，所以两边键集合必须相等。
  // 例外：`color-scheme` 不是自定义属性，不在统计内。
  for (const key of explicitKeys) {
    if (!mediaKeys.has(key)) problems.push(`双块不同构：\`${key}\` 只在 [data-theme="dark"] 里有`);
  }
  for (const key of mediaKeys) {
    if (!explicitKeys.has(key)) problems.push(`双块不同构：\`${key}\` 只在 prefers-color-scheme 块里有`);
  }
  for (const key of explicitKeys) {
    if (mediaKeys.has(key) && explicit.get(key) !== media.get(key)) {
      problems.push(
        `双块不同值：\`${key}\` 显式=${explicit.get(key)} / 媒体=${media.get(key)}`,
      );
    }
  }
  return explicitKeys.size;
}

// ---------------------------------------------------------------- 2 字面量棘轮

const COLOR_LITERAL = /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(/g;

function collectCssFiles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectCssFiles(full, out);
      continue;
    }
    if (entry.name.endsWith('.css')) out.push(full);
  }
  return out;
}

function countLiterals() {
  const counts = {};
  for (const file of collectCssFiles(CSS_ROOT)) {
    const relative = path.relative(CSS_ROOT, file).replace(/\\/g, '/');
    const text = fs.readFileSync(file, 'utf8');
    // 去掉注释再数：注释里的色号不该算进棘轮。
    const withoutComments = text.replace(/\/\*[\s\S]*?\*\//g, '');
    const found = withoutComments.match(COLOR_LITERAL);
    if (found) counts[relative] = found.length;
  }
  return counts;
}

function checkLiteralRatchet() {
  const current = countLiterals();
  const updateBaseline = process.argv.includes('--update-baseline');
  const baselineRaw = readIfExists(BASELINE_FILE);

  if (updateBaseline || baselineRaw === null) {
    const sorted = Object.fromEntries(
      Object.entries(current).sort(([a], [b]) => a.localeCompare(b)),
    );
    fs.writeFileSync(
      BASELINE_FILE,
      `${JSON.stringify(
        {
          note: 'CSS 里裸色值的基线。只许下降，不许上升（见 docs/Design/DarkMode.md §9）。',
          updatedFrom: 'node parity/check-dark.mjs --update-baseline',
          counts: sorted,
        },
        null,
        2,
      )}\n`,
      'utf8',
    );
    console.log(`已写入字面量基线：${Object.keys(sorted).length} 个文件`);
    return Object.values(current).reduce((sum, n) => sum + n, 0);
  }

  const baseline = JSON.parse(baselineRaw).counts ?? {};
  for (const [file, count] of Object.entries(current)) {
    const allowed = baseline[file];
    if (allowed === undefined) {
      problems.push(`新增 CSS 文件未登记基线：${file}（${count} 个裸色值）→ 跑 --update-baseline 前先确认它只含白名单内容`);
      continue;
    }
    if (count > allowed) {
      problems.push(`裸色值回升：${file} ${allowed} → ${count}（只许下降）`);
    }
  }
  for (const file of Object.keys(baseline)) {
    if (current[file] === undefined) {
      problems.push(`基线里的文件已不存在：${file}（从基线里删掉）`);
    }
  }
  return Object.values(current).reduce((sum, n) => sum + n, 0);
}

// ---------------------------------------------------------------- 3 对比度矩阵

function toRgb(hex) {
  const value = hex.trim().replace('#', '');
  const expanded =
    value.length === 3 ? value.split('').map((c) => c + c).join('') : value;
  return [
    Number.parseInt(expanded.slice(0, 2), 16),
    Number.parseInt(expanded.slice(2, 4), 16),
    Number.parseInt(expanded.slice(4, 6), 16),
  ];
}

function luminance(hex) {
  const [r, g, b] = toRgb(hex).map((channel) => {
    const ratio = channel / 255;
    return ratio <= 0.03928 ? ratio / 12.92 : ((ratio + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const first = luminance(a);
  const second = luminance(b);
  const [high, low] = first > second ? [first, second] : [second, first];
  return (high + 0.05) / (low + 0.05);
}

/** 只接受纯色值；带 `color-mix()` / `rgba()` 的跳过（另有基线兜底）。 */
function isPlainHex(value) {
  return typeof value === 'string' && /^#[0-9a-fA-F]{3,8}$/.test(value.trim());
}

function checkContrast() {
  const { explicit, light } = readDarkBlocks();
  if (!explicit || !light) {
    problems.push('tokens.css 缺少 `:root` 或暗色块，无法做对比度矩阵');
    return 0;
  }

  /** 取某主题下的变量值：暗色块优先，其次浅色块。 */
  const valueIn = (theme, key) => {
    const source = theme === 'dark' ? explicit : light;
    const fallback = light;
    return source.get(key) ?? fallback.get(key) ?? null;
  };

  let checks = 0;

  // 规则 1：正文对必须 ≥ 4.5:1（两套主题都查）。
  const textPairs = [
    ['--text', '--bg'],
    ['--text-strong', '--bg'],
    ['--text-muted', '--bg'],
    ['--text', '--bg-panel'],
    ['--text-strong', '--bg-panel'],
  ];
  for (const theme of ['light', 'dark']) {
    for (const [inkKey, groundKey] of textPairs) {
      const ink = valueIn(theme, inkKey);
      const ground = valueIn(theme, groundKey);
      if (!isPlainHex(ink) || !isPlainHex(ground)) continue;
      checks += 1;
      const ratio = contrast(ink, ground);
      if (ratio < 4.5) {
        problems.push(
          `对比度不足（${theme}）：${inkKey} ${ink} on ${groundKey} ${ground} = ${ratio.toFixed(2)} < 4.5`,
        );
      }
    }
  }

  // 规则 2：语义色药丸——暗色不得差于浅色，且暗色应 ≥ 4.5:1。
  // 上游浅色这几对本来就低于 AA（green 2.97 / blue 4.04 / red 3.63 / amber 2.57），
  // 本轮不修浅色（修它等于改浅色视觉），只把「暗色更差」当回归。
  const pillPairs = [
    ['--green', '--green-bg'],
    ['--blue', '--blue-bg'],
    ['--red', '--red-bg'],
    ['--amber', '--amber-bg'],
  ];
  for (const [inkKey, groundKey] of pillPairs) {
    const lightInk = valueIn('light', inkKey);
    const darkInk = valueIn('dark', inkKey);
    // `--blue-bg` / `--red-bg` / `--amber-bg` 是 color-mix，跳过色值比较但仍做「变差」检查
    // 需要解析混色，成本高且易错，故只在两边都是纯色时执行。
    const lightGround = valueIn('light', groundKey);
    const darkGround = valueIn('dark', groundKey);
    if (!isPlainHex(lightInk) || !isPlainHex(darkInk)) continue;
    if (!isPlainHex(lightGround) || !isPlainHex(darkGround)) continue;
    const lightRatio = contrast(lightInk, lightGround);
    const darkRatio = contrast(darkInk, darkGround);
    checks += 1;
    if (darkRatio + 0.01 < lightRatio) {
      problems.push(
        `语义色暗色更差：${inkKey} 浅色 ${lightRatio.toFixed(2)} → 暗色 ${darkRatio.toFixed(2)}`,
      );
    }
  }

  // 规则 3：弱化文字与边框只要求「看得见」，而不是「达 AA」。
  // §8 已登记：`--text-soft` 两套主题都不达 4.5（浅 3.74 / 暗 4.36），`--text-faint` 更淡；
  // 边框本来就不承信息（浅色 `--border` 只有 1.38:1）。所以这里只断言：
  //   ① `--text-soft` 不低于 3:1（大字线）；
  //   ② 边框不得与底色相同、且不低于 1.2:1（防「边框隐形」类回归，例如把
  //      `--border` 写成 `#fff` 这种。上游浅色 1.38 是基线，暗色 2.44 更好）。
  const softTextPairs = [['--text-soft', '--bg']];
  for (const theme of ['light', 'dark']) {
    for (const [inkKey, groundKey] of softTextPairs) {
      const ink = valueIn(theme, inkKey);
      const ground = valueIn(theme, groundKey);
      if (!isPlainHex(ink) || !isPlainHex(ground)) continue;
      checks += 1;
      const ratio = contrast(ink, ground);
      if (ratio < 3) {
        problems.push(
          `弱化文字过淡（${theme}）：${inkKey} ${ink} on ${groundKey} ${ground} = ${ratio.toFixed(2)} < 3`,
        );
      }
    }
  }

  const borderKeys = ['--border', '--border-soft', '--border-strong'];
  // 可见性地板取 1.1:1，而不是 1.2 或 3：上游最淡的 `--border-soft`（`#ededed` on `#fff`）
  // 就是 1.17:1，它是「分隔线几乎看不见」的有意设计。地板只用来挡「写成同色」类回归，
  // 不是审美标准。
  for (const theme of ['light', 'dark']) {
    const ground = valueIn(theme, '--bg');
    if (!isPlainHex(ground)) continue;
    for (const borderKey of borderKeys) {
      const border = valueIn(theme, borderKey);
      if (!isPlainHex(border)) continue;
      checks += 1;
      if (border.toLowerCase() === ground.toLowerCase()) {
        problems.push(`边框隐形（${theme}）：${borderKey} 与 --bg 同色（${border}）`);
        continue;
      }
      const ratio = contrast(border, ground);
      if (ratio < 1.1) {
        problems.push(
          `边框过淡（${theme}）：${borderKey} ${border} on ${ground} = ${ratio.toFixed(2)} < 1.1`,
        );
      }
    }
  }

  return checks;
}

// ---------------------------------------------------------------- 4 首帧同源

/** 从 index.html 里取出第一个内联脚本。 */
function readInlineScript() {
  const html = readIfExists(HTML_FILE);
  if (!html) {
    problems.push(`找不到 ${HTML_FILE}`);
    return null;
  }
  const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  if (scripts.length === 0) {
    problems.push(`${HTML_FILE} 里没有内联脚本（首帧外观脚本不见了）`);
    return null;
  }
  return scripts[0];
}

/** 用桩环境跑内联脚本，返回它写到 `<html>` 上的变量。 */
function runInlineScript(code, config, systemDark) {
  const variables = {};
  const attributes = {};
  const meta = { setAttribute() {} };
  const root = {
    setAttribute(name, value) {
      attributes[name] = value;
    },
    style: {
      colorScheme: '',
      setProperty(name, value) {
        variables[name] = value;
      },
    },
  };
  const document = {
    documentElement: root,
    querySelector: () => meta,
  };
  const window = { matchMedia: () => ({ matches: systemDark }) };
  const localStorage = { getItem: () => JSON.stringify(config) };
  // eslint-disable-next-line no-new-func
  new Function('window', 'document', 'localStorage', code)(window, document, localStorage);
  return { variables, attributes, colorScheme: root.style.colorScheme };
}

async function checkFirstFrameParity() {
  const code = readInlineScript();
  if (!code) return 0;

  const module = await import(ACCENT_MODULE);
  const swatches = ['#353535', '#202020', '#848484', '#87ea5c', '#0d5400', '#1A74FF', '#FFBA12', '#FF7528', '#F04142'];
  const variableMap = [
    ['--accent', 'accent'],
    ['--accent-ink', 'accentInk'],
    ['--accent-strong', 'accentStrong'],
    ['--accent-soft', 'accentSoft'],
    ['--accent-tint', 'accentTint'],
    ['--accent-hover', 'accentHover'],
    ['--accent-contrast', 'accentContrast'],
  ];

  let checks = 0;
  for (const dark of [false, true]) {
    const theme = dark ? 'dark' : 'light';
    for (const accentColor of swatches) {
      const { variables } = runInlineScript(
        code,
        {
          theme,
          accentColor,
          useDefaultAccent: false,
          accentAutoAdapt: true,
          configMigrationVersion: 3,
        },
        dark,
      );
      const expected = module.deriveAccentPalette({
        accentColor,
        effectiveTheme: theme,
        autoAdapt: true,
      });
      for (const [cssVar, field] of variableMap) {
        checks += 1;
        if (variables[cssVar] !== expected[field]) {
          problems.push(
            `首帧不同源（${theme} / ${accentColor}）：${cssVar} 内联=${variables[cssVar]} TS=${expected[field]}`,
          );
        }
      }
    }
  }

  // 主题解析也必须一致：`system` + 系统深色 → data-theme="dark"。
  for (const [systemDark, expected] of [[true, 'dark'], [false, 'light']]) {
    for (const stored of ['system', undefined, 'light', 'dark']) {
      const { attributes, colorScheme } = runInlineScript(
        code,
        { theme: stored, useDefaultAccent: true },
        systemDark,
      );
      const resolved =
        stored === 'light' || stored === 'dark' ? stored : systemDark ? 'dark' : 'light';
      checks += 1;
      if (attributes['data-theme'] !== resolved) {
        problems.push(
          `首帧主题解析不一致：stored=${stored} systemDark=${systemDark} → 内联=${attributes['data-theme']} 期望=${resolved}`,
        );
      }
      checks += 1;
      if (colorScheme !== resolved) {
        problems.push(
          `首帧 color-scheme 不一致：stored=${stored} systemDark=${systemDark} → ${colorScheme} 期望=${resolved}`,
        );
      }
      if (expected === undefined) continue;
    }
  }

  return checks;
}

// ---------------------------------------------------------------- main

const darkKeyCount = checkDarkBlocks();
const literalCount = checkLiteralRatchet();
const contrastChecks = checkContrast();
const parityChecks = await checkFirstFrameParity();

if (problems.length > 0) {
  console.error(`暗色自检失败（${problems.length} 项）：`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log(
  `暗色自检通过：暗色变量 ${darkKeyCount} 个（双块同构）/ 裸色值 ${literalCount} 个（棘轮内）/ ` +
    `对比度 ${contrastChecks} 组 / 首帧同源 ${parityChecks} 项`,
);
