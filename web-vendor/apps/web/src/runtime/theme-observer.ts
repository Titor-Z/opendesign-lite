/**
 * 主题的运行时观测。
 *
 * od-patch: LM-020 补丁前，六个消费点各自写了一份「挂载时读一次主题」的逻辑
 * （`shiki.ts`、`MentionNode.ts`、`ConnectorLogo.tsx`、`SketchEditor.tsx`、
 * `TerminalViewer.tsx`、`sketch-colors.ts`）。它们不会自己失效，但主题一被切换
 * （用户点设置、系统改外观）画面就只有新挂载的部分是对的。本文件把这套观察收敛成
 * 一个单例，各处只订阅。
 *
 * 两个「变化源」必须都听：
 *   1. `html[data-theme]` 变化 —— 用户显式切换主题；
 *   2. `prefers-color-scheme` 变化 —— 主题为 `system` 时系统改了外观。
 *
 * 写方只有一个：`state/appearance.ts` 的 `applyAppearanceToDocument()`。
 * 本文件只读不写，所以不会出现「观察 → 写 → 再观察」的自激环。
 */
import { resolveEffectiveTheme } from '../state/appearance';
import type { EffectiveTheme } from '../state/accent-contrast';

const DARK_QUERY = '(prefers-color-scheme: dark)';

/** 是否有 `matchMedia`（SSR 与部分测试环境没有）。 */
function hasMatchMedia(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function';
}

/**
 * 当前生效主题。
 *
 * 优先读 `data-theme`（那是唯一真相，已由 `applyAppearanceToDocument` 解析成两态）；
 * 属性缺失时才回落到 `prefers-color-scheme`——与上游 CSS 的
 * `html:not([data-theme])` 兜底规则保持同一判据。
 */
export function currentEffectiveTheme(): EffectiveTheme {
  if (typeof document === 'undefined') return 'light';
  const attribute = document.documentElement.getAttribute('data-theme');
  if (attribute === 'dark' || attribute === 'light') return attribute;
  if (!hasMatchMedia()) return 'light';
  return resolveEffectiveTheme('system');
}

/** 是否深色。给「只需要一个布尔」的地方用（如画布取色）。 */
export function isDarkTheme(): boolean {
  return currentEffectiveTheme() === 'dark';
}

/** 订阅系统外观变化。只在 `prefers-color-scheme` 真的翻转时触发。 */
export function subscribeSystemTheme(listener: () => void): () => void {
  if (!hasMatchMedia()) return () => {};
  const media = window.matchMedia(DARK_QUERY);
  // 老宿主只有 `addListener`（Safari < 14 / 旧 Electron）。
  if (typeof media.addEventListener === 'function') {
    media.addEventListener('change', listener);
    return () => media.removeEventListener('change', listener);
  }
  media.addListener(listener);
  return () => media.removeListener(listener);
}

/**
 * 订阅「生效主题发生变化」。
 *
 * 两个变化源合并成一个回调，且**按值去重**：只有 `light` ↔ `dark` 真的翻转
 * 才通知一次。重绘昂贵（代码高亮要重新跑一遍 shiki），所以不能用「属性被碰过」
 * 当判据——`applyAppearanceToDocument` 在重复应用同一主题时也会写属性。
 *
 * 返回退订函数。
 */
export function observeEffectiveTheme(listener: (theme: EffectiveTheme) => void): () => void {
  let last = currentEffectiveTheme();

  const notify = (): void => {
    const next = currentEffectiveTheme();
    if (next === last) return;
    last = next;
    listener(next);
  };

  const disposers: Array<() => void> = [];
  if (typeof document !== 'undefined' && typeof MutationObserver === 'function') {
    const observer = new MutationObserver(notify);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    disposers.push(() => observer.disconnect());
  }
  disposers.push(subscribeSystemTheme(notify));

  return () => {
    for (const dispose of disposers) dispose();
  };
}
