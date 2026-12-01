// G1 冒烟：起 vite preview，取首页，确认返回了带 #root 的 HTML。
//
//   node parity/smoke-preview.mjs
import { spawn } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';

const PORT = Number(process.env.PORT ?? 4399);
const child = spawn('node', ['node_modules/vite/bin/vite.js', 'preview', '--port', String(PORT), '--strictPort', '--host', '127.0.0.1'], {
  cwd: 'web-vite',
  stdio: 'ignore',
});

try {
  await delay(8000);
  const response = await fetch(`http://127.0.0.1:${PORT}/`);
  const html = await response.text();
  const script = /src="([^"]+)"/.exec(html)?.[1] ?? '(无)';
  process.stdout.write(`状态码 ${response.status}\n`);
  process.stdout.write(`HTML 长度 ${html.length}\n`);
  process.stdout.write(`含 #root：${html.includes('id="root"') ? '是' : '否'}\n`);
  process.stdout.write(`入口脚本 ${script}\n`);

  // 深度链接必须回落到同一个 HTML（SPA）。
  const deep = await fetch(`http://127.0.0.1:${PORT}/projects/abc`);
  process.stdout.write(`深度链接状态码 ${deep.status}\n`);

  const exitCode = response.status === 200 && html.includes('id="root"') ? 0 : 1;
  process.exitCode = exitCode;
} finally {
  child.kill();
}
