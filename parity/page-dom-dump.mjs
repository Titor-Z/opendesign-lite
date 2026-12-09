// 一次性 DOM 侦察：打印输入框与按钮候选，供脚本化点击定位选择器。
//   node parity/page-dom-dump.mjs <url>
import { setTimeout as delay } from 'node:timers/promises';
import { spawn } from 'node:child_process';
import { rmSync } from 'node:fs';

const CHROME = `${process.env.LOCALAPPDATA}\\Google\\Chrome Dev\\Application\\chrome.exe`;
const PORT = 9224;
const url = process.argv[2];
const profile = 'D:\\opendesign-lite\\logs\\chrome-dom';
rmSync(profile, { recursive: true, force: true });

const browser = spawn(CHROME, [
  '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
  `--user-data-dir=${profile}`, `--remote-debugging-port=${PORT}`, '--window-size=1440,900', url,
], { stdio: 'ignore' });

let wsUrl;
for (let i = 0; i < 40 && !wsUrl; i++) {
  await delay(250);
  try {
    const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
    wsUrl = targets.find((t) => t.type === 'page' && t.url.includes('127.0.0.1'))?.webSocketDebuggerUrl;
  } catch { /* 未就绪 */ }
}

const socket = new WebSocket(wsUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener('open', resolve, { once: true });
  socket.addEventListener('error', reject, { once: true });
});
let nextId = 0;
const pending = new Map();
socket.addEventListener('message', (event) => {
  const payload = JSON.parse(event.data);
  if (payload.id && pending.has(payload.id)) {
    const { resolve } = pending.get(payload.id);
    pending.delete(payload.id);
    resolve(payload.result);
  }
});
const send = (method, params = {}) => new Promise((resolve) => {
  const id = ++nextId;
  pending.set(id, { resolve });
  socket.send(JSON.stringify({ id, method, params }));
});

await send('Runtime.enable');
await delay(12000);

const result = await send('Runtime.evaluate', {
  expression: `(() => {
    const describe = (el) => ({
      tag: el.tagName.toLowerCase(),
      type: el.getAttribute('type'),
      role: el.getAttribute('role'),
      aria: el.getAttribute('aria-label'),
      testid: el.getAttribute('data-testid'),
      cls: (el.className ?? '').toString().slice(0, 60),
      text: (el.innerText ?? '').trim().slice(0, 24),
      editable: el.isContentEditable,
      disabled: el.disabled === true,
    });
    const inputs = Array.from(document.querySelectorAll('textarea, input, [contenteditable="true"]')).map(describe);
    const buttons = Array.from(document.querySelectorAll('button')).map(describe);
    return {
      inputs, buttons, path: location.pathname,
      bodyLen: document.body.innerHTML.length,
      elementCount: document.querySelectorAll('*').length,
      htmlHead: document.body.innerHTML.slice(0, 700),
    };
  })()`,
  returnByValue: true,
});

process.stdout.write(JSON.stringify(result.result.value, null, 1));
socket.close();
browser.kill();
process.exitCode = 0;
