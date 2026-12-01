// Ground truth for the critique scoreboard: composite formula, convergence
// rule and fallback election.
//
//   node --experimental-transform-types scoreboard-harness.ts > scoreboard-cases.jsonl
import {
  computeComposite,
  decideRound,
  selectFallbackRound,
} from './node/scoreboard.ts';
import { defaultCritiqueConfig } from './node/critique.ts';

process.stderr.write(`node ${process.version}\n`);

const cfg = defaultCritiqueConfig();

const SCORE_SETS = {
  empty: {},
  criticOnly: { critic: 8 },
  designerZeroWeight: { designer: 2, critic: 9 },
  allFive: { designer: 7, critic: 8.5, brand: 9, a11y: 6, copy: 10 },
  twoRoles: { brand: 5, copy: 6 },
  fractional: { critic: 7.25, a11y: 8.75 },
  zeroScores: { designer: 0, critic: 0 },
  highPrecision: { critic: 8.3333333, brand: 9.1111111, copy: 7.7777777 },
};
for (const [name, scores] of Object.entries(SCORE_SETS)) {
  process.stdout.write(`${JSON.stringify({
    fn: 'composite',
    name,
    scores,
    out: computeComposite(scores, cfg.weights),
  })}\n`);
}

const DECISIONS = [
  [8, 0], [7.999999999, 0], [8, 1], [10, 0], [0, 0], [9.5, 3],
];
for (const [composite, mustFix] of DECISIONS) {
  process.stdout.write(`${JSON.stringify({
    fn: 'decide',
    composite,
    mustFix,
    out: decideRound(composite, mustFix, cfg),
  })}\n`);
}

const ROUND_SETS = {
  none: [],
  one: [[1, 7]],
  bestIsFirst: [[1, 9], [2, 7], [3, 8]],
  bestIsMiddle: [[1, 7], [2, 9.5], [3, 8]],
  tieBreaksToLater: [[1, 9], [2, 9]],
  allZero: [[1, 0], [2, 0]],
};
for (const [name, raw] of Object.entries(ROUND_SETS)) {
  const rounds = raw.map(([n, composite]) => ({ n, scores: {}, mustFix: 0, composite }));
  for (const policy of ['ship_best', 'ship_last', 'fail']) {
    const picked = selectFallbackRound(rounds, policy);
    process.stdout.write(`${JSON.stringify({
      fn: 'fallback',
      name,
      policy,
      rounds: raw,
      out: picked ? picked.n : null,
    })}\n`);
  }
}

process.stderr.write('scoreboard cases written\n');
