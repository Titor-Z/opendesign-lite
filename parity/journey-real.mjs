// 真 agent 黄金旅程：用真实 pi + 指定模型跑一轮，断言 SSE 帧序列。
//
//   node parity/journey-real.mjs [--model XingChenAGI/Xing4.1-Preview]
//
// 与 journey.mjs 的区别：不注入假 agent，真的拉起 pi 调模型（默认用免费模型）。
// 耗时以分钟计，因此不进 CI；单独跑。
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { binaryPath } from './lib/identity.mjs';

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback;
};

const MODEL = option('model', 'XingChenAGI/Xing4.1-Preview');
const PORT = Number(option('port', '7463'));
const DATA = 'data-journey-real';
const WAIT_MS = Number(option('timeout', '240000'));
const OUT = 'parity/journey-real.sse.txt';

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

const server = spawn(
  binaryPath(),
  ['--port', String(PORT), '--data', DATA, '--seed'],
  { stdio: 'ignore', env: { ...process.env, OD_PI_MODEL: MODEL } },
);

const results = [];
const check = (label, ok, extra = '') => {
  results.push(ok);
  process.stdout.write(`${ok ? 'OK  ' : 'FAIL'} ${label}${extra ? ` — ${extra}` : ''}\n`);
};

try {
  await delay(2500);
  check('服务已启动', (await fetch(`http://127.0.0.1:${PORT}/healthz`)).status === 200);

  const startedAt = Date.now();
  const response = await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ text: 'Reply with exactly: OK' }),
  });
  check('发消息返回 200', response.status === 200);

  // 读流，直到 agent.done 或超时。
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let text = '';
  const deadline = Date.now() + WAIT_MS;
  while (Date.now() < deadline) {
    const { value, done } = await reader.read();
    if (done) break;
    text += decoder.decode(value, { stream: true });
    if (text.includes('event: agent.done')) break;
  }
  const elapsed = ((Date.now() - startedAt) / 1000).toFixed(1);
  writeFileSync(OUT, text);
  process.stdout.write(`\n流共 ${text.length} 字节，耗时 ${elapsed}s，已写入 ${OUT}\n`);

  const events = [...text.matchAll(/event: (\S+)/g)].map((match) => match[1]);
  check('收到 agent.usage 帧', events.includes('agent.usage'), [...new Set(events)].join(','));
  check('收到 agent.text_delta 帧', events.includes('agent.text_delta'));
  check('收到 agent.done 帧', events.includes('agent.done'));

  const doneLine = text.split('\n').find((line) => line.startsWith('data: ') && line.includes('"askedUser"'));
  if (doneLine) {
    const payload = JSON.parse(doneLine.slice('data: '.length));
    process.stdout.write(`done: text=${JSON.stringify(payload.text)} truncated=${payload.truncated}\n`);
    check('模型输出了正文', typeof payload.text === 'string' && payload.text.trim().length > 0, payload.text?.slice(0, 60));
    check('正常结束不算截断', payload.truncated === false);
  } else {
    check('解析出 agent.done 载荷', false);
  }

  const failures = results.filter((ok) => !ok).length;
  process.stdout.write(`\n${results.length - failures} / ${results.length} 通过\n`);
  process.exitCode = failures === 0 ? 0 : 1;
} finally {
  server.kill();
  await delay(500);
  rmSync(DATA, { recursive: true, force: true });
}
