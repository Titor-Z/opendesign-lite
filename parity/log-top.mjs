// 容错解析采集日志：并发写曾导致行交错，这里按 `{"method"` 切块尽量还原。
import { readFileSync } from 'node:fs';

const raw = readFileSync('logs/missing-calls.jsonl', 'utf8');
const counts = new Map();
let bad = 0;
let good = 0;

for (const line of raw.split('\n')) {
  const start = line.indexOf('{"method"');
  if (start < 0) continue;
  // 一行里可能粘了两条记录：取第一个完整对象。
  let depth = 0;
  let end = -1;
  for (let index = start; index < line.length; index += 1) {
    const ch = line[index];
    if (ch === '{') depth += 1;
    else if (ch === '}') {
      depth -= 1;
      if (depth === 0) {
        end = index;
        break;
      }
    }
  }
  if (end < 0) {
    bad += 1;
    continue;
  }
  try {
    const record = JSON.parse(line.slice(start, end + 1));
    const key = `${record.method} ${record.path}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
    good += 1;
  } catch {
    bad += 1;
  }
}

process.stdout.write(`可解析 ${good} 行，坏 ${bad} 行\n`);
const rows = [...counts].sort((left, right) => right[1] - left[1]);
for (const [key, count] of rows.slice(0, 20)) {
  process.stdout.write(`${String(count).padStart(4)}  ${key}\n`);
}
