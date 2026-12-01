// Ground truth for the flow layer's streaming front door: feeds upstream
// `createOdNextRunProtocol` the same text in several chunk shapes and records
// the visible deltas plus the final parsed reply.
//
//   node --experimental-transform-types flow-harness.ts > flow-cases.jsonl
import { createOdNextRunProtocol } from './node/flow/protocol.ts';

process.stderr.write(`node ${process.version}\n`);

const KEY = '5e819e50c013db87';

/** 覆盖：纯计划、粘在末句的 marker、代码块内、引用、错误 key、非末行、遗留机器块、空计划。 */
const TEXTS = {
  plain: 'Plan: ship one page.\n',
  exact: `Plan: ship one page.\n<od-production-ready key="${KEY}" />`,
  glued: `Plan: ship one page.<od-production-ready key="${KEY}" />`,
  noSlash: `Plan: ship one page.\n<od-production-ready key="${KEY}">`,
  bare: `Plan: ship one page.\nod-production-ready key="${KEY}"`,
  wrongKey: `Plan: ship one page.\n<od-production-ready key="0000000000000000" />`,
  fenced: `Plan: ship one page.\n\`\`\`\n<od-production-ready key="${KEY}" />\n\`\`\`\n`,
  inlineCode: `Plan: ship one page.\n\`<od-production-ready key="${KEY}" />\`\n`,
  notFinal: `Plan.\n<od-production-ready key="${KEY}" />\nMore prose after the marker.\n`,
  emptyPlan: `<od-production-ready key="${KEY}" />`,
  legacyBlock: `Plan: ship one page.\n<open-design-runtime-state version="1">{"a":1}</open-design-runtime-state>\n<od-production-ready key="${KEY}" />`,
  legacyUnclosed: `Plan.\n<open-design-plan-contract>{"x":2}`,
  tagSplitAcrossChunks: `Plan: ship one page.\n<od-production-ready key="${KEY}" />`,
  crlf: `Plan: ship one page.\r\n<od-production-ready key="${KEY}" />\r\n`,
};

function chunk(source, size) {
  if (size <= 0) return [source];
  const out = [];
  for (let index = 0; index < source.length; index += size) {
    out.push(source.slice(index, index + size));
  }
  return out;
}

for (const [name, text] of Object.entries(TEXTS)) {
  for (const size of [0, 3, 1]) {
    const protocol = createOdNextRunProtocol({}, KEY);
    const deltas = [];
    for (const piece of chunk(text, size)) {
      deltas.push(protocol.push(piece, true));
    }
    const finished = protocol.finish();
    process.stdout.write(`${JSON.stringify({
      name,
      chunk: size,
      deltas,
      visibleTail: finished.visibleTail,
      parsed: finished.parsed,
    })}\n`);
  }
}

process.stderr.write('flow cases written\n');
