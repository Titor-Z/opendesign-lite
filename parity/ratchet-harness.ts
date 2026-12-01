// Ground truth for the rollout ratchet decision matrix.
//
//   node --experimental-transform-types ratchet-harness.ts > ratchet-cases.jsonl
import { evaluateRollout } from './node/ratchet.ts';

process.stderr.write(`node ${process.version}\n`);

const NOW = new Date('2026-05-13T00:00:00Z');
const dayMs = 24 * 60 * 60 * 1000;
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);

function series(days, shipped, clean, runs = 10, adapter = 'claude') {
  return Array.from({ length: days }, (_, offset) => ({
    date: iso(NOW.getTime() - offset * dayMs),
    adapter,
    shippedRate: shipped,
    cleanParseRate: clean,
    totalRuns: runs,
  }));
}

const CASES = {
  fullWindowPromote: { current: 'M1', history: series(14, 0.95, 0.99) },
  fullWindowAtM3: { current: 'M3', history: series(14, 0.95, 0.99) },
  oneDayOnly: { current: 'M1', history: series(1, 0.99, 0.99) },
  thirteenDays: { current: 'M1', history: series(13, 0.99, 0.99) },
  demote: { current: 'M2', history: series(1, 0.3, 0.99) },
  demoteAtM0: { current: 'M0', history: series(1, 0.3, 0.99) },
  nearMiss: { current: 'M1', history: series(14, 0.85, 0.99) },
  cleanParseMiss: { current: 'M1', history: series(14, 0.99, 0.9) },
  weightedAcrossAdapters: {
    current: 'M1',
    history: [
      ...series(14, 0.99, 0.99, 90, 'a'),
      ...series(14, 0.5, 0.5, 10, 'b'),
    ],
  },
  invalidWindowZero: { current: 'M1', history: series(3, 0.99, 0.99), windowDays: 0 },
  invalidWindowNegative: { current: 'M1', history: series(3, 0.99, 0.99), windowDays: -5 },
  invalidShipped: { current: 'M1', history: series(3, 0.99, 0.99), shippedThreshold: 1.5 },
  invalidClean: { current: 'M1', history: series(3, 0.99, 0.99), cleanParseThreshold: -0.1 },
  fractionalWindow: { current: 'M1', history: series(3, 0.99, 0.99), windowDays: 3.9 },
  outOfWindowRows: { current: 'M1', history: series(20, 0.99, 0.99), windowDays: 14 },
  badRunsIgnored: {
    current: 'M1',
    history: [
      ...series(14, 0.99, 0.99),
      { date: iso(NOW.getTime()), adapter: 'x', shippedRate: 0.1, cleanParseRate: 0.1, totalRuns: 0 },
    ],
  },
  emptyHistory: { current: 'M0', history: [] },
};

for (const [name, params] of Object.entries(CASES)) {
  const out = evaluateRollout({ ...params, now: () => NOW });
  process.stdout.write(`${JSON.stringify({ name, params: { ...params, nowMs: NOW.getTime() }, out })}\n`);
}

process.stderr.write('ratchet cases written\n');
