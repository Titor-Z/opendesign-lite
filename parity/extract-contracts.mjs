// Copies the upstream contracts modules the continuation turn needs into
// parity/node, beside the prompt modules `sync.mjs` already puts there, so Node
// executes the real code instead of a re-typed copy. Import specifiers are
// rewritten from `.js` to `.ts` (the only change applied), and one barrel import
// is pointed at the two modules it actually names.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';

const UPSTREAM = process.env.OD_UPSTREAM ?? 'D:/open-design';
const ROOT = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const NODE = join(ROOT, 'node');
const SRC = join(UPSTREAM, 'packages', 'contracts', 'src');

for (const stale of ['api', 'strategies', 'critique', 'flow', 'artifacts']) rmSync(join(NODE, stale), { recursive: true, force: true });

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
  ['api/question-form-markup.ts', 'api/question-form-markup.ts'],
  ['api/run-completeness.ts', 'api/run-completeness.ts'],
  ['critique.ts', 'critique.ts'],
  ['artifacts/chat-protocol-context.ts', 'artifacts/chat-protocol-context.ts'],
  ['artifacts/od-card.ts', 'artifacts/od-card.ts'],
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

// 调度层的流式前端：production-marker.ts（daemon 版，与 prompts 里的同名文件不同）与 protocol.ts。
for (const [from, to] of [
  ['apps/daemon/src/strategies/od-next/production-marker.ts', 'flow/production-marker.ts'],
  ['apps/daemon/src/strategies/od-next/protocol.ts', 'flow/protocol.ts'],
]) {
  put(join(NODE, to), toTs(readFileSync(join(UPSTREAM, from), 'utf8')));
}

// Design Jury 的 canonical transcript：测试要离线可跑，所以拷进 crate 的 tests 目录。
const FIXTURE_SRC = join(UPSTREAM, 'apps/daemon/src/critique/__fixtures__/v1');
const FIXTURE_DEST = join(ROOT, '..', 'crates', 'od-jury', 'tests', 'fixtures');
rmSync(FIXTURE_DEST, { recursive: true, force: true });
for (const name of readdirSync(FIXTURE_SRC)) {
  if (!name.endsWith('.txt')) continue;
  put(join(FIXTURE_DEST, name), readFileSync(join(FIXTURE_SRC, name)));
}

// Design Jury 的流式解析器：只有 errors.js 一个相对依赖，其余均为 type-only 导入。
for (const [from, to] of [
  ['apps/daemon/src/critique/errors.ts', 'critique/errors.ts'],
  ['apps/daemon/src/critique/parsers/v1.ts', 'critique/parsers/v1.ts'],
]) {
  put(join(NODE, to), toTs(readFileSync(join(UPSTREAM, from), 'utf8')));
}

console.log('copied upstream contracts modules into', NODE);
