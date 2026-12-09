import { getOpenDesignHost } from '@open-design/host';
import type { AppTheme } from '../types';
import {
  ACCENT_GROUND,
  deriveAccentPalette,
  FALLBACK_ACCENT,
  normalizeHex,
  type EffectiveTheme,
} from './accent-contrast';

/**
 * 外观状态机。
 *
 * od-patch: LM-016 上游已把主题设置删除、`data-theme` 降为常量（理由：workspace 面无暗色
 * token）。我们恢复了三态主题，因此本文件不能再钳住 `dark`/`system`。
 * 完整理由见 docs/Extensions.md EXT-008，配色体系见 docs/Design/DarkMode.md。
 */

/** `applyAppearanceToDocument` 会写入 `<html>` 的强调色变量。 */
const ACCENT_VARS = [
  '--accent',
  '--accent-ink',
  '--accent-strong',
  '--accent-soft',
  '--accent-tint',
  '--accent-hover',
  '--accent-contrast',
] as const;

export const DEFAULT_ACCENT_COLOR = FALLBACK_ACCENT;

/** 设置面板里可选的颜色。第一个是默认色。 */
export const ACCENT_SWATCHES = [
  DEFAULT_ACCENT_COLOR,
  '#202020',
  '#848484',
  '#87ea5c',
  '#0d5400',
  '#1A74FF',
  '#FFBA12',
  '#FF7528',
  '#F04142',
] as const;

/** 默认主题：跟随系统。 */
export const DEFAULT_THEME: AppTheme = 'system';

/** 校验并归一用户选的强调色；不合法返回 null。 */
export function normalizeAccentColor(value: unknown): string | null {
  return normalizeHex(value);
}

/** 取可用的强调色，不合法时回落默认值。 */
export function resolveAccentColor(value: unknown): string {
  return normalizeAccentColor(value) ?? DEFAULT_ACCENT_COLOR;
}

/** 校验持久化的主题值；不合法返回 null。 */
export function normalizeTheme(value: unknown): AppTheme | null {
  switch (value) {
    case 'system':
    case 'light':
    case 'dark':
      return value;
    default:
      return null;
  }
}

/**
 * 取可用的主题值。
 *
 * 与上游的关键差别：上游这里会把 `dark`/`system` **强制掰回** `light`
 * （`resolveAppTheme`），我们只做「不合法就回落默认」，合法的三态原样保留。
 */
export function resolveTheme(persisted?: AppTheme | null): AppTheme {
  return normalizeTheme(persisted) ?? DEFAULT_THEME;
}

/**
 * 把三态主题解析成实际生效的两态。
 *
 * `system` 走 `prefers-color-scheme`；SSR 与测试环境下没有 `matchMedia`，
 * 一律按浅色处理（上游的 `themeInitScript` 也是这个兜底）。
 */
export function resolveEffectiveTheme(theme: AppTheme): EffectiveTheme {
  if (theme !== 'system') return theme;
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return 'light';
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

/** `meta[name=theme-color]` 的取值：跟上生效主题，否则手机地址栏会停在浅色。 */
const THEME_COLOR_META: Record<EffectiveTheme, string> = {
  light: '#f7f7f7',
  dark: '#202020',
};

/** 写入 `meta[name=theme-color]`；没有该标签时补一个。 */
function applyThemeColorMeta(effective: EffectiveTheme): void {
  let meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (!meta) {
    meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.appendChild(meta);
  }
  meta.content = THEME_COLOR_META[effective];
}

/** `applyAppearanceToDocument` 的入参。 */
export interface ApplyAppearanceInput {
  /** 三态主题。省略时按默认（跟随系统）。 */
  theme?: AppTheme | null;
  /** 用户选的强调色。 */
  accentColor?: string | null;
  /** 关掉后强调色文字不做对比度适配。 */
  accentAutoAdapt?: boolean;
  /** 打开时忽略 `accentColor`，锁默认配色。 */
  useDefaultAccent?: boolean;
}

/**
 * 把外观写到 `<html>`。
 *
 * 三件事一次做完，缺一个就会出现「首帧色 ≠ 挂载后色」：
 * 1. `data-theme` 写**生效值**（`light`/`dark`，不写 `system`）——所有 CSS 分支只认两态；
 * 2. `color-scheme` 跟着写，系统级控件（滚动条、输入框）才会跟着走；
 * 3. `meta[theme-color]` 跟着写。另外把派生出的强调色变量铺上去。
 *
 * 返回生效主题，调用方可以用它决定是否要重绘依赖主题的内容（例如代码高亮）。
 */
export function applyAppearanceToDocument(input: ApplyAppearanceInput = {}): EffectiveTheme {
  const effective = resolveEffectiveTheme(resolveTheme(input.theme));
  const root = document.documentElement;

  root.setAttribute('data-theme', effective);
  root.style.colorScheme = effective;
  applyThemeColorMeta(effective);

  // 桌面壳：原生窗口外观（macOS 的 vibrancy 玻璃）必须与主题同步，
  // 否则浅色应用会浮在深色玻璃上。特性探测——浏览器与旧版宿主没有这个能力。
  getOpenDesignHost()?.appearance?.setTheme(effective);

  const palette = deriveAccentPalette({
    accentColor: input.accentColor,
    effectiveTheme: effective,
    autoAdapt: input.accentAutoAdapt !== false,
    forcedAccent: input.useDefaultAccent === true ? DEFAULT_ACCENT_COLOR : null,
  });
  const variables: Record<(typeof ACCENT_VARS)[number], string> = {
    '--accent': palette.accent,
    '--accent-ink': palette.accentInk,
    '--accent-strong': palette.accentStrong,
    '--accent-soft': palette.accentSoft,
    '--accent-tint': palette.accentTint,
    '--accent-hover': palette.accentHover,
    '--accent-contrast': palette.accentContrast,
  };
  for (const name of ACCENT_VARS) {
    root.style.setProperty(name, variables[name]);
  }
  return effective;
}

/** 供其它模块断言「强调色相对画布的最低对比度」，避免各处重复写字面量。 */
export { ACCENT_GROUND, deriveAccentPalette };
