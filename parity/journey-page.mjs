// 页面级旅程：逐个访问前端启动时会打到的接口，断言不再是 501。
//
//   node parity/journey-page.mjs
//
// 这不是「接口都存在」的证明，而是「页面初始化不会再撞 501」的证明。
// 实现了的接口返回 200；明确不做的域（见 rust/SURFACE.md）预期仍是 501，
// 单独列出来，避免它们悄悄变成「没人管」。
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync } from 'node:fs';

const PORT = Number(process.env.PORT ?? 7499);
const DATA = 'data-journey-page';

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

const server = spawn('target/release/od-server.exe', ['--port', String(PORT), '--data', DATA, '--seed'], {
  stdio: 'ignore',
});

const results = [];
const check = (label, ok, extra = '') => {
  results.push(ok);
  process.stdout.write(`${ok ? 'OK  ' : 'FAIL'} ${label}${extra ? ` — ${extra}` : ''}\n`);
};

// 期望 200 的启动期接口。
const EXPECT_OK = [
  ['GET', '/healthz'],
  ['GET', '/api/health'],
  ['GET', '/api/version'],
  ['GET', '/api/projects'],
  ['GET', '/api/projects/p1'],
  ['GET', '/api/projects/p1/conversations'],
  ['GET', '/api/projects/p1/conversations/c1/messages'],
  ['GET', '/api/templates'],
  ['GET', '/api/mcp/servers'],
  ['GET', '/api/whats-new'],
];

// 明确不做的域（SURFACE.md 第一节），预期 501 并进入采集日志。
const EXPECT_501 = ['/api/workspace/directory', '/api/connectors', '/api/marketplaces'];

try {
  await delay(2000);

  for (const [method, path] of EXPECT_OK) {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`, { method });
    const text = await response.text();
    check(`${method} ${path} → 200`, response.status === 200, `实际 ${response.status} ${text.slice(0, 40)}`);
  }

  for (const path of EXPECT_501) {
    const response = await fetch(`http://127.0.0.1:${PORT}${path}`);
    check(`${path} → 501（明确不做）`, response.status === 501, `实际 ${response.status}`);
  }

  const failures = results.filter((ok) => !ok).length;
  process.stdout.write(`\n${results.length - failures} / ${results.length} 通过\n`);
  process.exitCode = failures === 0 ? 0 : 1;
} finally {
  server.kill();
  await delay(300);
  rmSync(DATA, { recursive: true, force: true });
}
