// Ground truth for the critique contract layer: defaults, config validation
// outcomes and grammar stripping.
//
//   node --experimental-transform-types contract-harness.ts > contract-cases.jsonl
import {
  defaultCritiqueConfig,
  CritiqueConfigSchema,
  PANELIST_ROLES,
  FALLBACK_POLICIES,
  DEGRADED_REASONS,
  FAILED_CAUSES,
  PARSER_WARNING_KINDS,
  ROUND_DECISIONS,
  SHIP_STATUSES,
  CRITIQUE_INLINE_TAGS,
  CRITIQUE_BLOCK_TAGS,
  CRITIQUE_PROTOCOL_VERSION,
  stripCritiqueGrammar,
} from './node/critique.ts';

process.stderr.write(`node ${process.version}\n`);

process.stdout.write(`${JSON.stringify({
  fn: 'constants',
  out: {
    PANELIST_ROLES,
    FALLBACK_POLICIES,
    DEGRADED_REASONS,
    FAILED_CAUSES,
    PARSER_WARNING_KINDS,
    ROUND_DECISIONS,
    SHIP_STATUSES,
    CRITIQUE_INLINE_TAGS,
    CRITIQUE_BLOCK_TAGS,
    CRITIQUE_PROTOCOL_VERSION,
  },
})}\n`);

process.stdout.write(`${JSON.stringify({ fn: 'defaults', out: defaultCritiqueConfig() })}\n`);

const base = defaultCritiqueConfig();
const MUTATIONS = {
  ok: {},
  maxRounds0: { maxRounds: 0 },
  maxRounds11: { maxRounds: 11 },
  maxRoundsFloat: { maxRounds: 2.5 },
  scoreScale0: { scoreScale: 0 },
  scoreScale101: { scoreScale: 101 },
  thresholdAbove: { scoreThreshold: 11 },
  thresholdTolerance: { scoreThreshold: 10 + 1e-10 },
  thresholdNegative: { scoreThreshold: -1 },
  perRoundTimeout: { perRoundTimeoutMs: 999 },
  parserMaxBlock: { parserMaxBlockBytes: 1023 },
  weightAbove: { weights: { ...base.weights, critic: 1.5 } },
  weightNegative: { weights: { ...base.weights, copy: -0.1 } },
  badPolicy: { fallbackPolicy: 'nope' },
  maxConcurrent0: { maxConcurrentRuns: 0 },
  castEmpty: { cast: [] },
};
for (const [name, patch] of Object.entries(MUTATIONS)) {
  const candidate = { ...base, ...patch };
  const parsed = CritiqueConfigSchema.safeParse(candidate);
  process.stdout.write(`${JSON.stringify({
    fn: 'validate',
    name,
    ok: parsed.success,
    message: parsed.success ? null : (parsed.error.issues[0]?.message ?? 'invalid'),
  })}\n`);
}

const TEXTS = [
  '<CRITIQUE_RUN version="1">\n<PANELIST role="Critic" score="9.0">已完成…</PANELIST>',
  '<PANELISTS>not a tag</PANELISTS>',
  'no tags at all',
  '<MUST_FIX id="1">fix it</MUST_FIX>',
  '<SHIP round="1">ok</SHIP>',
  '<ROUND n="1">x</ROUND>\n<ROUND_END n="1">y</ROUND_END>',
  '\n\n\n\n<CRITIQUE_RUN>x</CRITIQUE_RUN>\n\n\n\ntext',
  'a\n\n\n\nb',
  '<RESOLVED>x</RESOLVED>',
  '',
];
for (const text of TEXTS) {
  process.stdout.write(`${JSON.stringify({ fn: 'strip', text, out: stripCritiqueGrammar(text) })}\n`);
}

process.stderr.write('contract cases written\n');
