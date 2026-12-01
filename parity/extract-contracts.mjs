// Copies the upstream contracts modules the continuation turn needs into
// parity/node, beside the prompt modules `sync.mjs` already puts there, so Node
// executes the real code instead of a re-typed copy. Import specifiers are
// rewritten from `.js` to `.ts` (the only change applied), and one barrel import
// is pointed at the two modules it actually names.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';

const UPSTREAM = process.env.OD_UPSTREAM ?? 'D:/open-design';
const ROOT = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const NODE = join(ROOT, 'node');
const SRC = join(UPSTREAM, 'packages', 'contracts', 'src');

for (const stale of ['api', 'strategies', 'critique']) rmSync(join(NODE, stale), { recursive: true, force: true });

function toTs(source) {
  return source.replace(/(from\s+'[^']+)\.js'/g, "$1.ts'");
}

function put(target, source) {
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, source);
}

const FILES = [
  ['api/artifact-focus-marker.ts', 'api/artifact-focus-marker.ts'],
  ['api/done-marker.ts', 'api/done-marker.ts'],
  ['api/next-step-marker.ts', 'api/next-step-marker.ts'],
  ['prompts/ui-locale.ts', 'prompts/ui-locale.ts'],
  ['prompts/chat-turn-host-protocol.ts', 'prompts/chat-turn-host-protocol.ts'],
];

for (const [from, to] of FILES) {
  put(join(NODE, to), toTs(readFileSync(join(SRC, from), 'utf8')));
}

// cold-production.ts is upstream's cold-start fallback bundle. Only its barrel
// import changes: it is split into the two modules it names.
const cold = readFileSync(
  join(UPSTREAM, 'apps/daemon/src/strategies/od-next/cold-production.ts'),
  'utf8',
)
  .replace(
    /import\s*\{[^}]*\}\s*from\s*'@open-design\/contracts';/,
    "import { parseOdNextPromptBundleV2, serializeOdNextPromptBundleV2 } from '../prompts/od-next-prompt-bundle-v2.ts';\n"
      + "import { parseOdNextRequestTurnV1 } from '../prompts/od-next-prompt-bundle.ts';\n"
      + "import { renderOdNextProductionReadyInstructions } from '../prompts/od-next-production-marker.ts';",
  );
put(join(NODE, 'strategies/cold-production.ts'), cold);

// Design Jury 的流式解析器：只有 errors.js 一个相对依赖，其余均为 type-only 导入。
for (const [from, to] of [
  ['apps/daemon/src/critique/errors.ts', 'critique/errors.ts'],
  ['apps/daemon/src/critique/parsers/v1.ts', 'critique/parsers/v1.ts'],
]) {
  put(join(NODE, to), toTs(readFileSync(join(UPSTREAM, from), 'utf8')));
}

console.log('copied upstream contracts modules into', NODE);
