// 从 SSE 原始文件里抽出正文（agent text_delta 拼接），用于人工/脚本判定。
//   node parity/sse-text.mjs logs/t2-events.txt
import { readFileSync } from 'node:fs';

const file = process.argv[2];
const raw = readFileSync(file, 'utf8');
const parts = [];
for (const line of raw.split('\n')) {
  if (!line.startsWith('data: ')) continue;
  let payload;
  try {
    payload = JSON.parse(line.slice(6));
  } catch {
    continue;
  }
  if (payload.type === 'text_delta' && typeof payload.delta === 'string') {
    parts.push(payload.delta);
  }
}
const text = parts.join('');
process.stdout.write(`${text}\n`);
