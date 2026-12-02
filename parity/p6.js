import { readFileSync, writeFileSync } from 'node:fs';

const p = 'parity/journey-page.mjs';
let s = readFileSync(p, 'utf8');

// 上一轮把 body 克隆写错了：先 json() 再 clone 会炸。改成只 json() 一次。
s = s.replace(
  `    const created = await fetch(\`http://127.0.0.1:\${PORT}/api/runs\`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ projectId: 'p1', conversationId: 'c1', prompt: 'hello' }),
    });
    const runPayload = await created.clone().json();
    check('POST /api/runs 建运行', created.status === 201 && typeof runPayload.runId === 'string');`,
  `    const created = await fetch(\`http://127.0.0.1:\${PORT}/api/runs\`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ projectId: 'p1', conversationId: 'c1', prompt: 'hello' }),
    });
    const runPayload = await created.json();
    check('POST /api/runs 建运行', created.status === 201 && typeof runPayload.runId === 'string');`,
);

writeFileSync(p, s);
process.stdout.write('clone fixed\n');