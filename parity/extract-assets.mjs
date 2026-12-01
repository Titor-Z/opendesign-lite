// Copies the bundled OD Next strategy package and the three real atom bodies
// into assets/od-next so the Rust build embeds the exact upstream bytes.
//
// The package layout is mirrored 1:1 from the plugin root, because the package
// identity hash is a digest roster over those declared paths: a reshaped copy
// would produce a different `packageHash` than the daemon computes.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const UPSTREAM = process.env.OD_UPSTREAM ?? 'D:/open-design';
const ROOT = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const ASSETS = join(ROOT, '..', 'assets', 'od-next');
const PLUGIN = join(UPSTREAM, 'plugins/_official/scenarios/od-next-strategy');
const ATOMS = join(UPSTREAM, 'plugins/_official/atoms');

// Frontmatter stripping matches `stripFrontmatter` in
// apps/daemon/src/plugins/atom-bodies.ts, then the body is trimmed exactly like
// `buildValidatedStage` does.
function stripFrontmatter(raw) {
  if (!raw.startsWith('---')) return raw;
  const close = raw.indexOf('\n---', 3);
  if (close === -1) return raw;
  return raw.slice(close + 4).replace(/^\r?\n/, '');
}

const STRATEGY_FILES = [
  'open-design.json',
  'SKILL.md',
  'assets/core-system-prompt.md',
  'assets/general-orchestration.md',
  'references/task-profile-mapping.md',
];

const PROFILE_FILES = [
  'prototype.md',
  'ppt.md',
  'document.md',
  'image.md',
  'web-clone.md',
  'motion-design.md',
  'hyperframes.md',
  'webgl.md',
  'live-artifact.md',
  'video.md',
  'audio.md',
  'discovery.md',
];

const RESOURCE_FILES = [
  'prototype/device-frames/iphone.html',
  'prototype/device-frames/android.html',
  'prototype/device-frames/neutral.html',
  'prototype/layout.css',
];

const ATOM_FILES = ['discovery-question-form', 'direction-picker', 'todo-write'];

rmSync(join(ASSETS, 'strategy'), { recursive: true, force: true });
rmSync(join(ASSETS, 'atoms'), { recursive: true, force: true });

const written = [];
function put(target, source) {
  mkdirSync(join(target, '..'), { recursive: true });
  writeFileSync(target, readFileSync(source));
  written.push(target);
}

for (const relative of STRATEGY_FILES) {
  put(join(ASSETS, 'strategy', relative), join(PLUGIN, relative));
}
for (const relative of PROFILE_FILES) {
  put(
    join(ASSETS, 'strategy', 'assets/task-profiles', relative),
    join(PLUGIN, 'assets/task-profiles', relative),
  );
}
for (const relative of RESOURCE_FILES) {
  put(
    join(ASSETS, 'strategy', 'assets/task-profiles', relative),
    join(PLUGIN, 'assets/task-profiles', relative),
  );
}
for (const atom of ATOM_FILES) {
  const body = stripFrontmatter(readFileSync(join(ATOMS, atom, 'SKILL.md'), 'utf8')).trim();
  if (!body) throw new Error(`atom body is empty: ${atom}`);
  const target = join(ASSETS, 'atoms', `${atom}.md`);
  mkdirSync(join(target, '..'), { recursive: true });
  writeFileSync(target, body);
  written.push(target);
}

// The flat copies the previous assembler used are now a second source of truth.
for (const stale of ['core-system-prompt.md', 'general-orchestration.md']) {
  rmSync(join(ASSETS, stale), { force: true });
}
rmSync(join(ASSETS, 'task-profiles'), { recursive: true, force: true });

console.log(`copied ${written.length} strategy assets into ${ASSETS}`);
