// Keeps a repo-sized slice of the craft golden: every Nth resolve case plus
// every sections case (there are only a handful, and each one pins the
// markdown assembly).
//
//   node --experimental-transform-types craft-harness.ts > craft-cases.full.jsonl
//   node sample-craft-cases.ts craft-cases.full.jsonl craft-cases.jsonl 7
import { readFileSync, writeFileSync } from 'node:fs';

const [input = 'craft-cases.full.jsonl', output = 'craft-cases.jsonl', stride = '7'] = process.argv.slice(2);
const step = Number(stride);
const lines = readFileSync(input, 'utf8').split('\n').filter(Boolean);

const sections = lines.filter((line) => line.includes('"fn":"sections"'));
const resolve = lines.filter((line) => line.includes('"fn":"resolve"')).filter((_, i) => i % step === 0);

writeFileSync(output, [...resolve, ...sections].join('\n') + '\n');
console.log(`resolve ${resolve.length}, sections ${sections.length} -> ${output}`);
