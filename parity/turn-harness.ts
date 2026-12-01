// Ground truth for the production turn: the same three strings the daemon
// builds when the plan's marker settles, printed one after another with
// explicit delimiters so Rust can be diffed section by section.
//
//   node --experimental-transform-types turn-harness.ts \
//     --key <hex> [--done-key <hex>] [--locale zh-CN] \
//     --bundle <plan-turn bundle file> --plan <plan text file> \
//     --task <taskExecutionId> --index <taskRunIndex>
import { readFileSync } from 'node:fs';
import { renderChatTurnHostProtocolInstructions } from './node/prompts/chat-turn-host-protocol.ts';
import { composeOdNextMarkerProductionTurn } from './node/prompts/od-next-production-marker.ts';
import { composeColdProductionBundle } from './node/strategies/cold-production.ts';

function flag(name: string): string | undefined {
  const index = process.argv.indexOf(`--${name}`);
  return index >= 0 ? process.argv[index + 1] : undefined;
}

const key = flag('key');
if (!key) throw new Error('--key is required');
const doneKey = flag('done-key') ?? key;
const locale = flag('locale');
const taskExecutionId = flag('task') ?? 'task-execution-1';
const taskRunIndex = Number(flag('index') ?? '1');

const host = renderChatTurnHostProtocolInstructions(doneKey, 'od_next_production', locale).text;
const turn = composeOdNextMarkerProductionTurn({
  taskExecutionId,
  taskRunIndex,
  hostProtocolText: host,
});

const sections: string[] = [host, turn];

const bundleFile = flag('bundle');
const planFile = flag('plan');
if (bundleFile && planFile) {
  sections.push(
    composeColdProductionBundle({
      frozenBundleText: readFileSync(bundleFile, 'utf8'),
      planningReply: readFileSync(planFile, 'utf8'),
      productionTurn: turn,
    }),
  );
}

process.stdout.write(sections.map((section, i) => `===SECTION ${i}===\n${section}`).join('\n'));
