// Ground truth for the craft resolver: runs the real upstream functions and
// prints one JSON case per line, so the Rust port can be diffed case by case.
//
//   node --experimental-transform-types craft-harness.ts > craft-cases.jsonl
import { loadCraftSections, resolveCraftRequirements } from 'file:///D:/open-design/apps/daemon/src/craft.ts';

process.stderr.write(`node ${process.version}\n`);

const metadataKinds = [undefined, null, 'deck', 'other', 'site', 'image', ''];
const modeSets = [
  undefined,
  [],
  ['deck'],
  ['Deck'],
  [' deck '],
  ['deck', 'deck'],
  ['prototype'],
  ['deck', 'prototype'],
  ['PROTOTYPE', 'deck'],
  ['bad slug'],
  [''],
  ['-leading'],
  ['typo'],
];
const applySets = [undefined, [], ['typography'], ['color', 'typography'], ['typography', 'typography'], ['Color', ' color ']];
const exemptSets = [undefined, [], ['typography'], ['color'], ['Color', 'typography']];
const requireSets = [undefined, [], ['color'], ['color', 'a11y-baseline'], ['typography'], ['not-a-real-section']];

let emitted = 0;
for (const metadataKind of metadataKinds) {
  for (const skillModes of modeSets) {
    for (const freeformDeckSignal of [false, true]) {
      for (const applySet of applySets) {
        for (const requireSet of requireSets) {
          for (const exemptSet of exemptSets) {
            const input = {
              isWebCloneRun: false,
              metadataKind,
              skillModes,
              freeformDeckSignal,
              skillRequires: requireSet,
              designSystemApplies: applySet,
              designSystemExemptions: exemptSet,
            };
            const out = resolveCraftRequirements(input);
            process.stdout.write(`${JSON.stringify({ fn: 'resolve', input, out })}\n`);
            emitted++;
          }
        }
      }
    }
  }
}

// Web-clone runs short-circuit before anything else; one case proves it.
{
  const input = { isWebCloneRun: true, metadataKind: 'deck', skillModes: ['deck'], freeformDeckSignal: true, skillRequires: ['color'], designSystemApplies: ['typography'], designSystemExemptions: [] };
  process.stdout.write(`${JSON.stringify({ fn: 'resolve', input, out: resolveCraftRequirements(input) })}\n`);
  emitted++;
}

const craftDir = process.env.OD_CRAFT_DIR ?? 'D:/open-design/craft';
const sectionRequests = [
  [],
  ['typography'],
  ['color', 'typography'],
  ['typography', 'color'],
  ['Typography', 'color'],
  ['typography', 'typography'],
  ['missing-section', 'color'],
  ['bad slug', 'color'],
  ['', 'color'],
  ['a11y-baseline', 'anti-ai-slop', 'laws-of-ux'],
];
for (const requested of sectionRequests) {
  const out = await loadCraftSections(craftDir, requested);
  process.stdout.write(`${JSON.stringify({ fn: 'sections', craftDir, requested, out })}\n`);
  emitted++;
}

process.stderr.write(`cases ${emitted}\n`);
