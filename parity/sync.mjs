// Copies the upstream OD Next prompt modules into parity/node so Node's
// type-stripping can execute them. Import specifiers are rewritten from `.js`
// to `.ts`, which is the only change applied to upstream source.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';

const UPSTREAM = process.env.OD_UPSTREAM ?? 'D:/open-design';
const ROOT = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const DEST = join(ROOT, 'node');

rmSync(DEST, { recursive: true, force: true });

const FILES = [
  ['packages/contracts/src/prompts/canonical-xml.ts', 'prompts/canonical-xml.ts'],
  ['packages/contracts/src/prompts/od-next-prompt-bundle.ts', 'prompts/od-next-prompt-bundle.ts'],
  ['packages/contracts/src/prompts/od-next-prompt-bundle-v2.ts', 'prompts/od-next-prompt-bundle-v2.ts'],
  ['packages/contracts/src/prompts/od-next-production-marker.ts', 'prompts/od-next-production-marker.ts'],
  ['packages/contracts/src/prompts/od-next-strategy.ts', 'prompts/od-next-strategy.ts'],
  ['packages/contracts/src/prompts/comment-identity.ts', 'prompts/comment-identity.ts'],
];

for (const [from, to] of FILES) {
  const source = readFileSync(join(UPSTREAM, from), 'utf8')
    .replace(/(from\s+'[^']+)\.js'/g, "$1.ts'");
  const target = join(DEST, to);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, source);
}

// Only the two recipe constants are read; the real module pulls in zod.
mkdirSync(join(DEST, 'plugins'), { recursive: true });
writeFileSync(join(DEST, 'plugins/strategy-v2.ts'), [
  "export const OD_NEXT_STRATEGY_ID = 'od-next-strategy' as const;",
  "export const OD_NEXT_PROMPT_RECIPE_ID = 'od-next-plan-build-v2' as const;",
  'export type StrategyInputStageV2 = string;',
  'export type StrategyTaskTypeV2 = string;',
  '',
].join('\n'));

// Deck directives are unreachable for a UI-design run (deckIntent is false).
const unavailable = (name) => [
  `export function ${name}(): string {`,
  "  throw new Error('deck framework is out of scope for this app');",
  '}',
  '',
].join('\n');
writeFileSync(join(DEST, 'prompts/deck-framework.ts'), [
  "export type DeckFrameworkMode = 'canonical' | 'legacy_compatible';",
  unavailable('renderDeckFrameworkDirective'),
  unavailable('renderLegacyDeckCompatibilityDirective'),
].join('\n'));

cpSync(join(UPSTREAM, 'plugins/_official/scenarios/od-next-strategy'), join(DEST, 'strategy'), {
  recursive: true,
});
cpSync(join(UPSTREAM, 'plugins/_official/atoms'), join(DEST, 'atoms'), { recursive: true });

console.log('synced upstream prompt modules into', DEST);
