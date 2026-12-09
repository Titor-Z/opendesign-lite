// Ground-truth generator: runs the real upstream OD Next prompt code and prints
// the exact bundle the daemon would send. Rust must match this byte for byte.
import { readFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { basename, join } from 'node:path';
import {
  composeOdNextStrategyBundleHeadV2,
  composeOdNextStrategyStableRequestContextV2,
  odNextStrategyRecipeIdentityV2,
  OD_NEXT_PROMPT_STAGE_CONTRACT_V2,
} from './node/prompts/od-next-strategy.ts';
import {
  OD_NEXT_PROMPT_RECIPE_ID,
  OD_NEXT_STRATEGY_ID,
} from './node/plugins/strategy-v2.ts';
import { serializeOdNextPromptBundleV2 } from './node/prompts/od-next-prompt-bundle-v2.ts';
import { renderOdNextProductionReadyInstructions } from './node/prompts/od-next-production-marker.ts';

const HERE = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const NODE = join(HERE, 'node');
const STRATEGY = join(NODE, 'strategy');

function flag(name: string): string | undefined {
  const index = process.argv.indexOf(`--${name}`);
  return index >= 0 ? process.argv[index + 1] : undefined;
}
const brief = flag('brief') ?? 'Build a one-page landing page for a coffee shop.';
const taskType = flag('profile') ?? 'prototype';
const key = flag('key');
const snapshot = flag('snapshot') ?? '00000000-0000-4000-8000-000000000000';
const designSystemDir = flag('design-system');
const locale = flag('locale');
const agent = flag('agent');
const sessionMode = flag('session-mode');

const manifest = JSON.parse(readFileSync(join(STRATEGY, 'open-design.json'), 'utf8'));
const profiles: Array<{ taskType: string; path: string; version: string }> =
  manifest.od.strategy.assets.taskProfiles;
const profile = profiles.find((entry) => entry.taskType === taskType);
if (!profile) throw new Error(`unknown task profile: ${taskType}`);

function readAsset(relativePath: string): string {
  return readFileSync(join(STRATEGY, relativePath.replace(/^\.\//, '')), 'utf8');
}
function stripFrontmatter(raw: string): string {
  if (!raw.startsWith('---')) return raw;
  const close = raw.indexOf('\n---', 3);
  if (close === -1) return raw;
  return raw.slice(close + 4).replace(/^\r?\n/, '');
}
function atomBody(atom: string): string | undefined {
  const file = join(NODE, 'atoms', atom, 'SKILL.md');
  if (!existsSync(file)) return undefined;
  const body = stripFrontmatter(readFileSync(file, 'utf8')).trim();
  return body || undefined;
}

const activeStages = OD_NEXT_PROMPT_STAGE_CONTRACT_V2.map((stage) => ({
  name: stage.id,
  atoms: stage.atoms.map((name) => {
    const body = atomBody(name);
    return body ? { name, body } : { name };
  }),
}));

const recipe = {
  recipe: OD_NEXT_PROMPT_RECIPE_ID,
  strategyId: OD_NEXT_STRATEGY_ID,
  strategyVersion: manifest.version,
  snapshotId: snapshot,
  // Audit-only fields; they never enter the prompt, so any 64-hex value will do.
  packageHash: '0'.repeat(64),
  taskProfileDigest: '0'.repeat(64),
  taskProfileVersion: profile.version,
  taskType,
  executionProfile: 'filesystem' as const,
  coreStrategy: readAsset(manifest.od.strategy.assets.core.path),
  generalOrchestration: readAsset(manifest.od.strategy.assets.orchestration.path),
  taskSkill: readAsset(profile.path),
  activeStages,
};

const head = composeOdNextStrategyBundleHeadV2(recipe);
const recipeIdentity = odNextStrategyRecipeIdentityV2(recipe);

type StableContext = Parameters<typeof composeOdNextStrategyStableRequestContextV2>[0];
const stableContext: StableContext = {};
if (agent) stableContext.agentId = agent;
if (sessionMode) stableContext.sessionMode = sessionMode as never;
if (locale) stableContext.locale = locale;
if (designSystemDir) {
  const dir = designSystemDir;
  const designFile = join(dir, 'DESIGN.md');
  if (existsSync(designFile)) stableContext.designSystemBody = readFileSync(designFile, 'utf8');
  const usage = join(dir, 'USAGE.md');
  if (existsSync(usage)) stableContext.designSystemUsageMd = readFileSync(usage, 'utf8');
  const tokens = join(dir, 'tokens.css');
  if (existsSync(tokens)) stableContext.designSystemTokensCss = readFileSync(tokens, 'utf8');
  const components = join(dir, 'components.manifest.json');
  if (existsSync(components)) {
    stableContext.designSystemComponentsManifest = readFileSync(components, 'utf8');
  }
  const fixture = join(dir, 'components.html');
  if (existsSync(fixture)) stableContext.designSystemFixtureHtml = readFileSync(fixture, 'utf8');
  const projectManifest = join(dir, 'manifest.json');
  const id = basename(dir);
  if (existsSync(projectManifest)) {
    const parsed = JSON.parse(readFileSync(projectManifest, 'utf8'));
    if (parsed?.schemaVersion === 'od-design-system-project/v1' && parsed.id === id) {
      if (typeof parsed.name === 'string' && parsed.name.trim()) {
        stableContext.designSystemTitle = parsed.name.trim();
      }
      if (parsed.importMode) stableContext.designSystemImportMode = parsed.importMode;
    }
  }
}

const stablePrompt = composeOdNextStrategyStableRequestContextV2(stableContext, 'filesystem');
const gate = key ? renderOdNextProductionReadyInstructions(key) : '';

const bundle = serializeOdNextPromptBundleV2({
  ...head,
  taskMetadata: { taskType },
  context: {
    recipeIdentity,
    ...(stablePrompt ? { stableRequestContext: stablePrompt } : {}),
    ...(gate ? { clientSystemPrompt: gate } : {}),
  },
  userFirstPrompt: brief,
});

if (flag('system')) {
  // 指令切片：上游把它作为 daemonSystemPrompt 前置到用户请求之前
  // （`# Instructions (read first)`，见 runtimes/chat-prompt-inputs.ts）。
  // user_first_prompt 是树的最后一个元素，切点就是它开标签的位置。
  const cut = bundle.lastIndexOf('<user_first_prompt');
  if (cut === -1) throw new Error('user_first_prompt element missing');
  process.stdout.write(bundle.slice(0, cut).replace(/\s+$/, ''));
  process.exit(0);
}

process.stdout.write(bundle);
