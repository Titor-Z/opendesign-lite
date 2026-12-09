import type { HighlighterGeneric } from 'shiki';
import { currentEffectiveTheme } from './theme-observer';

let highlighterPromise: Promise<HighlighterGeneric<any, any>> | null = null;

const cache = new Map<string, string>();
const CACHE_MAX = 128;

function getHighlighter(): Promise<HighlighterGeneric<any, any>> {
  if (!highlighterPromise) {
    highlighterPromise = import('shiki/bundle/web').then(({ createHighlighter }) =>
      createHighlighter({
        themes: ['github-light-default', 'github-dark-default'],
        langs: [
          'javascript', 'typescript', 'tsx', 'jsx', 'html', 'css', 'json',
          'python', 'bash', 'shell', 'markdown', 'yaml', 'sql', 'rust',
          'go', 'java', 'c', 'cpp', 'swift', 'ruby', 'php', 'diff',
          'toml', 'xml', 'graphql', 'dockerfile',
        ],
      }),
    );
  }
  return highlighterPromise;
}

function isDarkMode(): boolean {
  // od-patch: LM-020 只读一处（`theme-observer`）：`data-theme` 优先，
  // 属性缺失时回落 `prefers-color-scheme`——与上游 CSS 的
  // `html:not([data-theme])` 兜底规则同一判据。
  return currentEffectiveTheme() === 'dark';
}

export async function highlightCode(code: string, lang: string): Promise<string> {
  const dark = isDarkMode();
  const cacheKey = `${dark ? 'd' : 'l'}:${lang}:${code}`;
  const cached = cache.get(cacheKey);
  if (cached) return cached;

  const highlighter = await getHighlighter();
  const loadedLangs = highlighter.getLoadedLanguages();
  if (!loadedLangs.includes(lang as any)) {
    return '';
  }

  const html = highlighter.codeToHtml(code, {
    lang,
    theme: dark ? 'github-dark-default' : 'github-light-default',
  });

  if (cache.size >= CACHE_MAX) {
    const first = cache.keys().next().value;
    if (first !== undefined) cache.delete(first);
  }
  cache.set(cacheKey, html);
  return html;
}
