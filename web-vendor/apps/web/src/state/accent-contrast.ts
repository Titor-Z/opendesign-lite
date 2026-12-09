/**
 * 强调色的主题感知派生。
 *
 * od-patch: LM-018 上游把用户选的强调色**无条件**写进 `--accent`，默认值 `#353535`
 * 落在暗色底 `#202020` 上就是黑底黑字（对比度 1.33:1），所有主按钮与选中态消失。
 * 本文件按 WCAG 对比度派生：不足 4.5:1 时保持色相/饱和度、只步进明度到达标。
 *
 * **本文件必须保持零依赖**（不 import 任何东西，包括类型）：
 * `parity/check-dark.mjs` 直接用 Node 的类型剥离 `import()` 它跑断言表，
 * 一旦引入外部 import，Node 侧就解析不到、单测退化成「两份实现互相比对」。
 *
 * 生效主题只有两态：`theme` 的三态（system/light/dark）由调用方先解析，
 * 这里只认 `'light' | 'dark'`。
 */

/** 生效主题。`system` 由调用方解析后才进入本模块。 */
export type EffectiveTheme = 'light' | 'dark';

/** 强调色的默认值。与 `state/appearance.ts` 的 `DEFAULT_ACCENT_COLOR` 必须一致。 */
export const FALLBACK_ACCENT = '#353535';

/** 强调色相对底色的最低对比度。WCAG AA 正文线。 */
export const MIN_ACCENT_CONTRAST = 4.5;

/** 每个主题的「画布底色」，强调色要在这个底上可辨。 */
export const ACCENT_GROUND: Record<EffectiveTheme, string> = {
  light: '#ffffff',
  dark: '#202020',
};

/** 强调色背景上的文字色候选：只在这两极里选对比更高者。 */
const CONTRAST_CANDIDATES = ['#202020', '#fafafa'] as const;

/** 校验并归一 `#rrggbb`；不合法时返回 null（调用方负责兜底）。 */
export function normalizeHex(value: unknown): string | null {
  if (typeof value !== 'string') return null;
  const trimmed = value.trim().toLowerCase();
  return /^#[0-9a-f]{6}$/.test(trimmed) ? trimmed : null;
}

/** 把 `#rrggbb` 拆成 0-255 的通道。 */
function toRgb(hex: string): [number, number, number] {
  const value = normalizeHex(hex) ?? FALLBACK_ACCENT;
  return [
    Number.parseInt(value.slice(1, 3), 16),
    Number.parseInt(value.slice(3, 5), 16),
    Number.parseInt(value.slice(5, 7), 16),
  ];
}

/** 把 0-255 的通道合成 `#rrggbb`。 */
function toHex(r: number, g: number, b: number): string {
  const clamp = (channel: number): number =>
    Math.max(0, Math.min(255, Math.round(channel)));
  return `#${[r, g, b].map((channel) => clamp(channel).toString(16).padStart(2, '0')).join('')}`;
}

/** WCAG 相对亮度（0 = 全黑，1 = 全白）。 */
export function relativeLuminance(hex: string): number {
  const [r, g, b] = toRgb(hex).map((channel) => {
    const ratio = channel / 255;
    return ratio <= 0.03928 ? ratio / 12.92 : ((ratio + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 对比度（1 ~ 21）。与参数顺序无关。 */
export function contrastRatio(a: string, b: string): number {
  const first = relativeLuminance(a);
  const second = relativeLuminance(b);
  const [high, low] = first > second ? [first, second] : [second, first];
  return (high + 0.05) / (low + 0.05);
}

/** RGB → HSL（h 0-360，s/l 0-1）。 */
function rgbToHsl(hex: string): [number, number, number] {
  const [r, g, b] = toRgb(hex).map((channel) => channel / 255) as [number, number, number];
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const lightness = (max + min) / 2;
  if (max === min) return [0, 0, lightness];
  const delta = max - min;
  const saturation =
    lightness > 0.5 ? delta / (2 - max - min) : delta / (max + min);
  const hue =
    max === r
      ? ((g - b) / delta + (g < b ? 6 : 0)) * 60
      : max === g
        ? ((b - r) / delta + 2) * 60
        : ((r - g) / delta + 4) * 60;
  return [hue, saturation, lightness];
}

/** HSL → RGB（只用于把步进后的明度写回 `#rrggbb`）。 */
function hslToHex(hue: number, saturation: number, lightness: number): string {
  const channel = (n: number): number => {
    const k = (n + hue / 30) % 12;
    const a = saturation * Math.min(lightness, 1 - lightness);
    return (lightness - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))) * 255;
  };
  return toHex(channel(0), channel(8), channel(4));
}

/**
 * 把颜色朝「更亮」或「更暗」步进，直到对 `ground` 的对比度达到 `target`。
 *
 * 色相与饱和度保持不变（强调色的识别性来自这两者），只动明度。
 * 步长 1%、上限 100 步；到 0 或 1 仍不达标时返回该极值
 * （纯黑或纯白都达不到说明 `target` 本身不现实，例如 21:1 在非纯黑背景上）。
 */
export function ensureContrast(
  hex: string,
  ground: string,
  target: number = MIN_ACCENT_CONTRAST,
): string {
  const normalized = normalizeHex(hex) ?? FALLBACK_ACCENT;
  if (contrastRatio(normalized, ground) >= target) return normalized;
  // 底色偏亮 → 把强调色压暗；底色偏暗 → 把强调色提亮。
  const direction = relativeLuminance(ground) > 0.5 ? -1 : 1;
  const [hue, saturation, startLightness] = rgbToHsl(normalized);
  for (let step = 1; step <= 100; step += 1) {
    const lightness = Math.max(0, Math.min(1, startLightness + direction * step * 0.01));
    const candidate = hslToHex(hue, saturation, lightness);
    if (contrastRatio(candidate, ground) >= target) return candidate;
    if (lightness === 0 || lightness === 1) return candidate;
  }
  return direction > 0 ? '#ffffff' : '#000000';
}

/** 强调色背景上的文字色：在两极里取对比更高者。 */
export function contrastInkOn(color: string): string {
  const [dark, light] = CONTRAST_CANDIDATES;
  return contrastRatio(dark, color) >= contrastRatio(light, color) ? dark : light;
}

/** `applyAppearanceToDocument` 要写进 `<html>` 的一组强调色变量。 */
export interface AccentPalette {
  /** 强调色**填充**（按钮底、选中底）。永远是用户选的原色，不做适配。 */
  accent: string;
  /**
   * 强调色**当文字/图标**时的颜色（`color: var(--accent)` 那些场景）。
   * 这是唯一会因对比度被改造的变量。
   */
  accentInk: string;
  /** 更重一档（描边、悬停态）。 */
  accentStrong: string;
  /** 12% 淡底。 */
  accentSoft: string;
  /** 6% 极淡底。 */
  accentTint: string;
  /** 悬停色。 */
  accentHover: string;
  /** 强调色背景上的文字色。 */
  accentContrast: string;
}

/** 派生输入。 */
export interface DeriveAccentInput {
  /** 用户选的强调色（`#rrggbb`）。不合法时用默认值。 */
  accentColor: string | null | undefined;
  /** 已解析的生效主题。 */
  effectiveTheme: EffectiveTheme;
  /** 关掉时 `accentInk` 也不适配（尊重用户，对比度自负）。 */
  autoAdapt: boolean;
  /** 「使用默认配色」打开时锁定的颜色；不传则不锁定。 */
  forcedAccent?: string | null;
}

/**
 * 派生一组强调色变量。
 *
 * **为什么填充色永不改**：一个颜色变量同时承担两种角色——填充（按钮底）与文字
 * （`color: var(--accent)` 的链接/图标）。用户选了霓虹绿 `#87ea5c` 时，它当**填充**
 * 完全可用（底上压暗字读得清），但当**文字**在白底上只有 1.5:1。
 * 如果为凑对比度去压暗填充色，会得到暗橄榄 `#358711`——等于改掉了用户刚选的颜色。
 * 所以正确的切法是按角色拆：填充保真、文字适配、填充上的字单独选极。
 *
 * 三条不变量：
 * 1. `accent` 与用户输入**逐字符相等**（除非 `forcedAccent` 锁定）。
 * 2. `accentInk` 对生效底色的对比度 ≥ 4.5:1（`autoAdapt=false` 时除外）。
 * 3. `accentContrast` 永远是与 `accent` 对比更高的那一极（不写死白或黑）。
 */
export function deriveAccentPalette(input: DeriveAccentInput): AccentPalette {
  const requested =
    normalizeHex(input.forcedAccent) ??
    normalizeHex(input.accentColor) ??
    FALLBACK_ACCENT;
  const ground = ACCENT_GROUND[input.effectiveTheme];
  const accentInk = input.autoAdapt
    ? ensureContrast(requested, ground, MIN_ACCENT_CONTRAST)
    : requested;
  // 混色比例与 `web-vite/index.html` 的 pre-hydration 脚本、上游 `accentVars()`
  // 三处必须保持一致，否则首帧与挂载后会有一次颜色跳变。
  return {
    accent: requested,
    accentInk,
    accentStrong: `color-mix(in srgb, ${requested} 82%, var(--text-strong))`,
    accentSoft: `color-mix(in srgb, ${requested} 12%, var(--bg-subtle))`,
    accentTint: `color-mix(in srgb, ${requested} 6%, var(--bg-panel))`,
    accentHover: `color-mix(in srgb, ${requested} 86%, var(--text-strong))`,
    accentContrast: contrastInkOn(requested),
  };
}
