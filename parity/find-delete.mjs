// 查采集日志里的 DELETE 调用（项目删除走哪个端点）。
import { readFileSync } from 'node:fs';

const counts = new Map();
for (const line of readFileSync('logs/missing-calls.jsonl', 'utf8').split('\n')) {
  const start = line.indexOf('{"method"');
  if (start < 0) continue;
  let depth = 0;
  let end = -1;
  for (let index = start; index < line.length; index += 1) {
    const ch = line[index];
    if (ch === '{') depth += 1;
    else if (ch === '}') {
      depth -= 1;
      if (depth === 0) { end = index; break; }
    }
  }
  if (end < 0) continue;
  try {
    const record = JSON.parse(line.slice(start, end + 1));
    const key = `${record.method} ${record.path}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  } catch { /* 坏行跳过 */ }
}

const deletes = [...counts].filter(([key]) => key.startsWith('DELETE') || key.includes('delete'));
process.stdout.write(deletes.length ? deletes.map(([key, n]) => `${n}  ${key}`).join('\n') : '日志里没有 DELETE 调用\n');