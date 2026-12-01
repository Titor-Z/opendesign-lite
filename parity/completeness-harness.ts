// Ground truth for the run-completeness acceptance predicates.
//
//   node --experimental-transform-types completeness-harness.ts > completeness-cases.jsonl
import {
  advanceAuthenticatedDoneCapture,
  eventsHaveAuthenticatedDoneConclusion,
  isTodoWriteToolName,
  stopReasonIsTruncation,
  strategyTaskProvesDelivery,
  textHasAuthenticatedDoneConclusion,
  textHasAuthenticatedDoneMarker,
  todoItemsFromTodoWriteInput,
  todoSnapshotHasUnfinishedWork,
  todoStatusIsUnfinished,
} from './node/api/run-completeness.ts';

process.stderr.write(`node ${process.version}\n`);

const KEY = '5e819e50c013db87';
const MARKER = `<od-done key="${KEY}"/>`;

function emit(fn, input, out) {
  process.stdout.write(`${JSON.stringify({ fn, input, out })}\n`);
}

for (const stopReason of ['max_tokens', 'max_output_tokens', 'end_turn', 'stop', '', null, 42]) {
  emit('stopReason', { stopReason }, stopReasonIsTruncation(stopReason));
}

for (const status of ['completed', 'pending', 'in_progress', 'stopped', 'COMPLETED', '', null, 7]) {
  emit('todoStatus', { status }, todoStatusIsUnfinished(status));
}

const DONE_TEXTS = {
  markerOnly: MARKER,
  markerThenProse: `${MARKER}\nDelivered index.html.`,
  markerThenWhitespace: `${MARKER}\n   \n`,
  proseThenMarker: `Done.\n${MARKER}`,
  markerTrailing: `Summary text ${MARKER}`,
  fenced: `\`\`\`\n${MARKER}\n\`\`\`\nAfter.`,
  inline: `see \`${MARKER}\` here`,
  wrongKey: '<od-done key="0000000000000000"/>\nAfter.',
  emptyKey: `${MARKER}\nAfter.`,
  doubleMarker: `${MARKER}\n${MARKER}\nAfter.`,
  nonAscii: `İstanbul\n${MARKER}\nTamam.`,
};
for (const [name, text] of Object.entries(DONE_TEXTS)) {
  const key = name === 'emptyKey' ? '' : KEY;
  emit('doneConclusion', { name, text, key }, textHasAuthenticatedDoneConclusion(text, key));
  emit('doneMarker', { name, text, key }, textHasAuthenticatedDoneMarker(text, key));
}

const captureRuns = {
  markerThenProse: [MARKER, '\nDelivered'],
  markerThenWhitespace: [MARKER, '\n  '],
  splitMarker: MARKER.split(''),
  proseOnly: ['Hello', ' world'],
};
for (const [name, deltas] of Object.entries(captureRuns)) {
  let state = null;
  let full = '';
  const states = [];
  for (const delta of deltas) {
    full += delta;
    state = advanceAuthenticatedDoneCapture({ fullVisibleText: full, delta, key: KEY, state });
    states.push(state);
  }
  emit('advance', { name, deltas }, states);
}

for (const name of [
  'TodoWrite', 'todowrite', 'TODO_WRITE', 'todo_write', 'update_plan', 'write_todos',
  'mcp__server__todo_write', 'mcp__server__todowrite', 'Todowrite', 'TodoWriteExtra', 'read', '', null,
]) {
  emit('todoToolName', { name }, isTodoWriteToolName(name));
}

const SNAPSHOTS = [
  [[{ status: 'completed' }]],
  [[{ status: 'pending' }]],
  [[{ status: 'completed' }, { status: 'in_progress' }]],
  [[]],
  [null],
  [[null]],
  [['text']],
  [{ status: 'pending' }],
  'nope',
];
for (const [todos] of SNAPSHOTS) {
  emit('todoSnapshot', { todos: todos === undefined ? null : todos }, todoSnapshotHasUnfinishedWork(todos));
}

const INPUTS = [
  { todos: [{ status: 'pending' }] },
  { plan: [{ status: 'in_progress' }] },
  { todos: [], plan: [{ status: 'pending' }] },
  {},
  null,
  [{ status: 'pending' }],
];
for (const input of INPUTS) {
  emit('todoItems', { input }, todoItemsFromTodoWriteInput(input) ?? null);
}

for (const strategyTask of [
  { terminal: true, outcome: 'completed', deliverableValid: true },
  { terminal: true, outcome: 'completed', deliverableValid: false },
  { terminal: true, outcome: 'failed', deliverableValid: true },
  { terminal: false, outcome: 'completed', deliverableValid: true },
  {},
  null,
]) {
  emit('provesDelivery', { strategyTask }, strategyTaskProvesDelivery(strategyTask));
}

const EVENT_SETS = {
  keyAndConclusion: [{ kind: 'done_key', key: KEY }, { kind: 'text', text: 'Done.' }],
  keyOnly: [{ kind: 'done_key', key: KEY }],
  textOnly: [{ kind: 'text', text: 'Done.' }],
  markerNoConclusion: [{ kind: 'done_key', key: KEY }, { kind: 'text', text: MARKER }],
  spacedKey: [{ kind: 'done_key', key: `  ${KEY}  ` }, { kind: 'text', text: `x${MARKER}` }],
  junk: [null, 3, 'text'],
  notArray: null,
};
for (const [name, events] of Object.entries(EVENT_SETS)) {
  emit('eventsDone', { name, events }, eventsHaveAuthenticatedDoneConclusion(events));
}

process.stderr.write('completeness cases written\n');
