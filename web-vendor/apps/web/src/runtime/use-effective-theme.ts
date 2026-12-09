import { useEffect, useState } from 'react';
import type { EffectiveTheme } from '../state/accent-contrast';
import { currentEffectiveTheme, observeEffectiveTheme } from './theme-observer';

/**
 * 订阅生效主题的 React hook。
 *
 * od-patch: LM-020 组件里「挂载时读一次 `data-theme`」的写法在主题切换后就会过时。
 * 这个 hook 是 `runtime/theme-observer.ts` 的 React 包装：读值走同一处
 * （`currentEffectiveTheme`，已处理 `system` 与属性缺失两种兜底），
 * 变化通知走同一处（按值去重，重复应用同一主题不会引起重渲染）。
 *
 * 返回 `'light' | 'dark'`。需要三态（含 `system`）请读配置里的 `theme`，
 * 而不是这个 hook——UI 分支永远只认两态。
 */
export function useEffectiveTheme(): EffectiveTheme {
  const [theme, setTheme] = useState<EffectiveTheme>(currentEffectiveTheme);

  useEffect(() => {
    // 挂载后立刻对一次：服务端/首帧读到的值可能与当前不一致
    // （例如 `<html data-theme>` 由 pre-hydration 脚本在更早的时刻写过）。
    setTheme(currentEffectiveTheme());
    return observeEffectiveTheme(setTheme);
  }, []);

  return theme;
}
