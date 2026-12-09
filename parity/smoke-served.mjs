// 运行时自检：起服务，确认首页带主题属性、CSS 能取到、MIME 正确。
//
//   node parity/smoke-served.mjs
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7457);
const server = spawn(binaryPath(), ['--port', String(PORT), '--data', 'data-smoke'], {
  stdio: 'ignore',
});

try {
  await delay(2500);
  const index = await (await fetch(`http://127.0.0.1:${PORT}/`)).text();
  const hasTheme = index.includes("data-theme");
  const cssRefs = [...index.matchAll(/href="(\/assets\/[^"]+\.css)"/g)].map((match) => match[1]);
  process.stdout.write(`首页含 data-theme：${hasTheme ? '是' : '否'}\n`);
  process.stdout.write(`CSS 引用 ${cssRefs.length} 个\n`);

  let bad = 0;
  for (const ref of cssRefs) {
    const response = await fetch(`http://127.0.0.1:${PORT}${ref}`);
    const text = await response.text();
    const type = response.headers.get('content-type') ?? '';
    const ok = response.status === 200 && type.startsWith('text/css');
    if (!ok) bad += 1;
    process.stdout.write(
      `${ok ? 'OK  ' : '异常 '} ${ref} ${response.status} ${type} ${(text.length / 1024).toFixed(0)}KB\n`,
    );
  }

  process.exitCode = hasTheme && bad === 0 && cssRefs.length > 0 ? 0 : 1;
} finally {
  server.kill();
}
