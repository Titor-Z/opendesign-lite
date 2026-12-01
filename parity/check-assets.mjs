// Verifies the copied host/asset files equal the upstream prompt constants
// (with exactly one trailing newline stripped, which the TS template literals
// do not have). Run after `extract-assets.mjs`.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const HERE = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const ROOT = join(HERE, '..');
const UPSTREAM = process.env.OD_UPSTREAM ?? 'D:/open-design';

const strategyTs = readFileSync(
  join(UPSTREAM, 'packages/contracts/src/prompts/od-next-strategy.ts'),
  'utf8',
);
const markerTs = readFileSync(
  join(UPSTREAM, 'packages/contracts/src/prompts/od-next-production-marker.ts'),
  'utf8',
);

function template(source, name) {
  const opener = "const " + name + " = `";
  let start = source.indexOf(opener);
  if (start >= 0) {
    const from = start + opener.length;
    const end = source.indexOf('`;', from);
    return source.slice(from, end);
  }
  const fn = new RegExp("export function " + name + "\\b[\\s\\S]*?return `([\\s\\S]*?)`;\\s*\n\}", "m");
  const m = source.match(fn);
  if (m) return m[1];
  throw new Error("missing " + name);
}

function norm(raw) { return raw.replace(/\r\n/g,'\n'); }

const checks = [
  ['assets/od-next/host/execution-and-security.md', template(strategyTs, 'EXECUTION_AND_SECURITY_SECTION')],
  ['assets/od-next/host/filesystem-execution.md', template(strategyTs, 'FILESYSTEM_EXECUTION_SECTION')],
  ['assets/od-next/host/discovery-and-planning.md', template(strategyTs, 'DISCOVERY_AND_PLANNING_SECTION')],
  ['assets/od-next/host/plan-output.md', template(markerTs, 'OD_NEXT_PLAN_OUTPUT_INSTRUCTIONS')],
];

let failed = false;
for (const [relative, expected] of checks) {
  const raw = readFileSync(join(ROOT, relative), 'utf8');
  const actual = norm(raw);
  const ok = actual === expected;
  if (!ok) failed = true;
  console.log(`${ok ? 'MATCH' : 'DIFF '} ${relative} (${raw.length} bytes)`);
}

const gateRaw = readFileSync(join(ROOT, 'assets/od-next/host/production-gate.md'), 'utf8');
const gate = stripOneNewline(gateRaw);
const keyed = template(markerTs, 'renderOdNextProductionReadyInstructions');
if (!gate.includes('@@KEY@@')) {
  console.log('DIFF  production-gate.md has no @@KEY@@ placeholder');
  failed = true;
}
const expectedGate = keyed
  .replace(/^\n/, '')
  .replace(/\$\{key\}/g, '@@KEY@@');
console.log(`${gate === expectedGate ? 'MATCH' : 'DIFF '} production-gate.md (${gateRaw.length} bytes)`);
if (gate !== expectedGate) failed = true;

const profileDir = join(ROOT, 'assets/od-next/strategy/assets/task-profiles');
for (const entry of readdirSync(profileDir)) {
  const file = join(profileDir, entry);
  if (!statSync(file).isFile()) continue;
  const text = readFileSync(file, 'utf8');
  const catalog = text.split('{{SKILL_CATALOG}}').length - 1;
  const root = text.split('{{SKILL_ROOT}}').length - 1;
  if (catalog || root) console.log(`placeholders ${entry}: catalog=${catalog} root=${root}`);
}

process.exit(failed ? 1 : 0);
