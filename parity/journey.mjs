// 黄金旅程（离线版）：起服务 → 种子项目 → POST 一条消息 → 断言 SSE 帧序列。
//
//   node parity/journey.mjs
//
// 用假 agent（crates/od-agent/tests/fixtures/fake-pi.mjs）跑，不花模型额度，
// 但走与真 pi **完全相同**的代码路径：spawn → stdout 逐行 → map_event →
// od-flow 过滤 → SSE 帧 → agent.done。
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7461);
const DATA = 'data-journey';
const FAKE = resolve('crates/od-agent/tests/fixtures/fake-pi.mjs');

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

const server = spawn(
  binaryPath(),
  ['--port', String(PORT), '--data', DATA, '--seed'],
  { stdio: 'ignore', env: { ...process.env, OD_PI_LAUNCHER: FAKE } },
);

const results = [];
function check(label, ok, extra = '') {
  results.push(ok);
  process.stdout.write(`${ok ? 'OK  ' : 'FAIL'} ${label}${extra ? ` — ${extra}` : ''}\n`);
}

try {
  await delay(2500);

  check('GET /healthz 200', (await fetch(`http://127.0.0.1:${PORT}/healthz`)).status === 200);

  const list = await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).json();
  check('种子项目出现在 /api/projects', list.projects?.length === 1, JSON.stringify(list.projects?.[0]?.id));

  const missing = await fetch(`http://127.0.0.1:${PORT}/api/projects/nope/conversations/c1/messages`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ text: 'hi' }),
  });
  check('未知项目发消息 → 404（不白拉子进程）', missing.status === 404);

  // 真正的旅程：一条消息 → SSE 帧序列。
  const response = await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ text: 'hello' }),
  });
  check('发消息返回 200', response.status === 200);
  check('响应是 text/event-stream', (response.headers.get('content-type') ?? '').includes('text/event-stream'));

  const text = await response.text();
  const events = [...text.matchAll(/event: (\S+)/g)].map((match) => match[1]);
  check('收到 agent.status 帧', events.includes('agent.status'), events.join(','));
  check('收到 agent.text_delta 帧', events.includes('agent.text_delta'));
  check('收到 agent.usage 帧', events.includes('agent.usage'));
  check('收到 agent.done 帧', events.includes('agent.done'));
  check('正文里出现假 agent 的输出', text.includes('Hello from fake pi'));
  check('done 携带收尾结论', text.includes('"askedUser"') && text.includes('"truncated"'));

  const failures = results.filter((ok) => !ok).length;
  process.stdout.write(`\n${results.length - failures} / ${results.length} 通过\n`);
  process.exitCode = failures === 0 ? 0 : 1;
} finally {
  server.kill();
  await delay(300);
  rmSync(DATA, { recursive: true, force: true });
}
