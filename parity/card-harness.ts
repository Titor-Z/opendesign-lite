// Ground truth for od-card splitting: runs the real upstream splitter over a
// corpus of bodies and prints the segments, so the port can be diffed.
//
//   node --experimental-transform-types card-harness.ts > card-cases.jsonl
import { splitOnOdCards, hasOdCard } from './node/artifacts/od-card.ts';

process.stderr.write(`node ${process.version}\n`);

const CARDS = {
  taskBrief: '{"kind":"task-brief","summary":"S","fields":[{"label":"L","value":"V"}]}',
  taskBriefTitleOnly: '{"title":"T"}',
  taskBriefEmpty: '{}',
  taskBriefFenced: '```json\n{"summary":"S"}\n```',
  taskBriefNotJson: 'not json',
  taskBriefArray: '[]',
  memory: '{"kind":"memory-applied","summary":"M","used":[{"name":"n","type":"project","id":"i"},{"name":"x","type":"weird"}]}',
  memoryNoName: '{"kind":"memory-applied","summary":"M","used":[{"type":"project"}]}',
  scorecard: '{"kind":"verify-scorecard","rows":[{"rule":"r","status":"fail","note":"n"}]}',
  scorecardDerived: '{"kind":"verify-scorecard","rows":[{"rule":"r","status":"autofixed"}]}',
  scorecardNoRows: '{"kind":"verify-scorecard","rows":[]}',
  rule: '{"kind":"rule-proposal","name":"n","assertion":"a"}',
  ruleWithCheck: '{"kind":"rule-proposal","name":"n","assertion":"a","check":"c","rationale":"r"}',
  brand: '{"kind":"brand-browser-assist","brandId":"b","url":"u"}',
  brandMissing: '{"kind":"brand-browser-assist"}',
  unknownKind: '{"kind":"nope","summary":"s"}',
  nonAscii: '{"kind":"task-brief","summary":"中文摘要","note":"说明"}',
};

const CASES = [];
for (const [name, body] of Object.entries(CARDS)) {
  CASES.push({ name, text: `<od-card type="${name.includes('scorecard') ? '' : ''}">${body}</od-card>`, attrs: '' });
}
CASES.push(
  { name: 'typeAttributeWins', text: '<od-card type="rule-proposal">{"kind":"task-brief","name":"n","assertion":"a"}</od-card>' },
  { name: 'attrsAndType', text: "<od-card type='task-brief'>{\"summary\":\"S\"}</od-card>" },
  { name: 'proseAround', text: 'before\n<od-card type="task-brief">{"summary":"S"}</od-card>\nafter' },
  { name: 'twoCards', text: '<od-card type="task-brief">{"summary":"A"}</od-card>mid<od-card type="task-brief">{"summary":"B"}</od-card>' },
  { name: 'unclosed', text: 'before <od-card type="task-brief">{"summary":"S"}' },
  { name: 'noCard', text: 'just prose' },
  { name: 'uppercaseTag', text: '<OD-CARD type="task-brief">{"summary":"S"}</OD-CARD>' },
  { name: 'uppercaseClose', text: '<od-card type="task-brief">{"summary":"S"}</OD-CARD>' },
  { name: 'nestedInsideBody', text: '<od-card type="task-brief">{"summary":"<od-card>"}</od-card>' },
);

for (const { name, text } of CASES) {
  process.stdout.write(`${JSON.stringify({ name, text, segments: splitOnOdCards(text), has: hasOdCard(text) })}\n`);
}

process.stderr.write('card cases written\n');
