// Ground truth for the question-form acceptance predicates: runs the real
// upstream functions on a corpus of bodies and prints one JSON case per line.
//
//   node --experimental-transform-types verify-harness.ts > verify-cases.jsonl
import {
  QUESTION_FORM_OPEN_RE,
  findQuestionFormCloseTag,
  questionFormBodyIsRenderable,
} from './node/api/question-form-markup.ts';

process.stderr.write(`node ${process.version}\n`);

const BODIES = [
  '',
  '   ',
  '{"questions":[{"id":"a","label":"A?"}]}',
  '{"questions":[]}',
  '{"questions":[{}]}',
  '{"questions":null}',
  '{"questions":[1,2]}',
  '[]',
  '[{"id":"a"}]',
  '[{}]',
  '[1]',
  '{}',
  '"text"',
  'null',
  'not json',
  '```json\n{"questions":[{"id":"a"}]}\n```',
  '```\n{"questions":[{"id":"a"}]}\n```',
  '```json\n{"questions":[]}\n```',
  '<question-select><option value="a">A</option></question-select>',
  '<question-select><option value="a">A</option><option value="b">B</option></question-select>',
  '<question-select></question-select>',
  '<question-select><option value="a"></option></question-select>',
  '<question-select><option value="a">A</option></question-select>\n<question-text>Why?</question-text>',
  '<question-text>Why?</question-text>',
  '<question-text>Why <b>now</b>?</question-text>',
  '<question-text>unclosed',
  '<question-select/><question-text/>',
  '<question-select/> trailing',
  'leading text <question-select/>',
  '<question-select><option>A</option></question-select><unexpected/>',
  '<QUESTION-SELECT><option value="a">A</option></QUESTION-SELECT>',
  '<question-select><option value="a">İstanbul</option></question-select>',
  '{"questions":[{"id":"a"}]}\n<question-text>x</question-text>',
];

const CLOSE_CASES = [
  ['</question-form>', 0, '</question-form>'],
  ['xxxx</QUESTION-FORM>', 4, '</question-form>'],
  ['İİİ</question-form>', 0, '</question-form>'],
  ['</question-form>', 1, '</question-form>'],
  ['no close here', 0, '</question-form>'],
  ['a</b>c</b>', 2, '</b>'],
  ['', 0, '</x>'],
];

for (const body of BODIES) {
  process.stdout.write(`${JSON.stringify({ fn: 'body', body, out: questionFormBodyIsRenderable(body) })}\n`);
}
for (const [text, from, closeTag] of CLOSE_CASES) {
  process.stdout.write(`${JSON.stringify({ fn: 'close', text, from, closeTag, out: findQuestionFormCloseTag(text, from, closeTag) })}\n`);
}
for (const sample of ['<question-form>', '<ask-question id="1">', '<QUESTION-FORM>', '<question-formx>', 'text']) {
  process.stdout.write(`${JSON.stringify({ fn: 'open', sample, out: QUESTION_FORM_OPEN_RE.test(sample) })}\n`);
}

process.stderr.write('verify cases written\n');
