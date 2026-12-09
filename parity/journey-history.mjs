// 持久化旅程：发一条消息 → 再读历史，必须能看到 user 与 assistant 两行。
//
//   node parity/journey-history.mjs [--real]
//
// 默认用假 agent（不花额度）；--real 则用真 pi + 免费模型。
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7465);
const DATA = 'data-journey-history';
const real = process.argv.includes('--real');
const env = { ...process.env };
if (!real) {
  env.OD_PI_LAUNCHER = resolve('crates/od-agent/tests/fixtures/fake-pi.mjs');
} else {
  env.OD_PI_MODEL = 'XingChenAGI/Xing4.1-Preview';
}

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

const server = spawn(binaryPath(), ['--port', String(PORT), '--data', DATA, '--seed'], {
  stdio: 'ignore',
  env,
});

const results = [];
const check = (label, ok, extra = '') => {
  results.push(ok);
  process.stdout.write(`${ok ? 'OK  ' : 'FAIL'} ${label}${extra ? ` — ${extra}` : ''}\n`);
};

try {
  await delay(2500);

  const empty = await (await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`)).json();
  check('初始历史为空', Array.isArray(empty.messages) && empty.messages.length === 0);

  const response = await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ text: 'Reply with exactly: OK' }),
  });
  check('发消息 200', response.status === 200);
  await response.text();

  // 等落库（收尾写入是异步的，给一点点时间）
  await delay(1200);

  const history = await (await fetch(`http://127.0.0.1:${PORT}/api/projects/p1/conversations/c1/messages`)).json();
  const rows = history.messages ?? [];
  check('历史里出现两条消息', rows.length === 2, `实际 ${rows.length}`);
  check('第一条是 user', rows[0]?.role === 'user', rows[0]?.content);
  check('第二条是 assistant', rows[1]?.role === 'assistant');
  check('assistant 正文非空', (rows[1]?.content ?? '').trim().length > 0, JSON.stringify(rows[1]?.content?.slice(0, 40)));
  check('正文里没有 od-done 标记', !(rows[1]?.content ?? '').includes('<od-done'));
  check('assistant 带运行状态', rows[1]?.runStatus === 'succeeded', rows[1]?.runStatus);
  check('位置从 0 递增', rows[0]?.position === 0 && rows[1]?.position === 1);

  const failures = results.filter((ok) => !ok).length;
  process.stdout.write(`\n${results.length - failures} / ${results.length} 通过\n`);
  process.exitCode = failures === 0 ? 0 : 1;
} finally {
  server.kill();
  await delay(300);
  rmSync(DATA, { recursive: true, force: true });
}
