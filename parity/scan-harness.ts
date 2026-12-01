// Ground truth for the question-form scan chain and the three completeness
// verdicts that depend on it.
//
//   node --experimental-transform-types scan-harness.ts > scan-cases.jsonl
import {
  countRenderableQuestionForms,
  emittedRenderableQuestionForm,
  scanQuestionForms,
} from './node/api/question-form-markup.ts';
import {
  eventsEndedByAskingUser,
  eventsEndedWithUnfinishedWork,
  turnEndedByAskingUser,
} from './node/api/run-completeness.ts';

process.stderr.write(`node ${process.version}\n`);

const FORM = '<question-form>{"questions":[{"id":"a","label":"A?"}]}</question-form>';
const BAD_FORM = '<question-form>not json</question-form>';
const OPEN_FORM = '<question-form>{"questions":[';
const CARD = `<od-card type="task-brief">{"summary":"S"}</od-card>`;
const CARD_WITH_FORM = `<od-card type="task-brief">{"summary":"${FORM}"}</od-card>`;

const TEXTS = {
  plainProse: 'Just a plan.\n',
  oneForm: `Plan.\n${FORM}\n`,
  formInFence: `Plan.\n\`\`\`\n${FORM}\n\`\`\`\n`,
  formInInlineCode: `see \`${FORM}\` here`,
  formInCard: `* item\n\n${CARD_WITH_FORM}\n`,
  formInValidCard: `Card:\n\n${CARD_WITH_FORM}\n`,
  unrenderable: `Plan.\n${BAD_FORM}\n`,
  unterminated: `Plan.\n${OPEN_FORM}`,
  nestedOpen: `<question-form>${FORM}`,
  twoForms: `${FORM}\n${FORM}`,
  formInHeading: `## ${FORM}\n`,
  formInListItem: `- ${FORM}\n`,
  cardThenForm: `${CARD}\n${FORM}\n`,
  badCardWithForm: `<od-card type="task-brief">{}</od-card>\n${FORM}`,
};

for (const [name, text] of Object.entries(TEXTS)) {
  process.stdout.write(`${JSON.stringify({
    name,
    text,
    scan: scanQuestionForms(text),
    count: countRenderableQuestionForms(text),
    emitted: emittedRenderableQuestionForm(text),
    turnEnded: turnEndedByAskingUser(text),
  })}\n`);
}

const KEY = '5e819e50c013db87';
const DONE = `<od-done key="${KEY}"/>`;
const EVENT_SETS = {
  noEvents: [],
  textOnlyPlan: [{ kind: 'text', text: 'Plan only.' }],
  asksQuestion: [{ kind: 'text', text: FORM }],
  asksInFence: [{ kind: 'text', text: `\`\`\`\n${FORM}\n\`\`\`` }],
  truncated: [{ kind: 'usage', stopReason: 'max_tokens' }],
  truncatedAndDone: [{ kind: 'usage', stopReason: 'max_tokens' }, { kind: 'done_key', key: KEY }, { kind: 'text', text: `x${DONE}` }],
  doneConclusion: [{ kind: 'done_key', key: KEY }, { kind: 'text', text: `${DONE}Delivered.` }],
  unfinishedTodos: [{ kind: 'tool_use', name: 'TodoWrite', input: { todos: [{ status: 'pending' }] } }],
  finishedTodos: [{ kind: 'tool_use', name: 'TodoWrite', input: { todos: [{ status: 'completed' }] } }],
  finishedTodosButAsks: [
    { kind: 'tool_use', name: 'TodoWrite', input: { todos: [{ status: 'pending' }] } },
    { kind: 'text', text: FORM },
  ],
  doneOutranksTodos: [
    { kind: 'tool_use', name: 'TodoWrite', input: { todos: [{ status: 'pending' }] } },
    { kind: 'done_key', key: KEY },
    { kind: 'text', text: `${DONE}Done.` },
  ],
  lastSnapshotWins: [
    { kind: 'tool_use', name: 'TodoWrite', input: { todos: [{ status: 'pending' }] } },
    { kind: 'tool_use', name: 'write_todos', input: { plan: [{ status: 'completed' }] } },
  ],
};
for (const [name, events] of Object.entries(EVENT_SETS)) {
  process.stdout.write(`${JSON.stringify({
    name,
    events,
    endedByAsking: eventsEndedByAskingUser(events),
    unfinished: eventsEndedWithUnfinishedWork(events),
  })}\n`);
}

process.stderr.write('scan cases written\n');
