// 页面探针：用 Chrome DevTools Protocol 打开一个页面，收集控制台/异常事件，
// 并周期性检查「页面是否还是活的」（挂载标记 + 可见文本长度）。
//
//   node parity/page-probe.mjs <url> [--seconds 60] [--shot logs/probe.png]
//
// 为什么需要它：白屏是客户端崩溃，纯 curl 看不到；本机没有 Playwright，
// 但 Node 22+ 自带 WebSocket，可以直接说 CDP。探针只读，不改被测页面。
import { setTimeout as delay } from 'node:timers/promises';
import { execFileSync, spawn } from 'node:child_process';
import { rmSync, writeFileSync } from 'node:fs';

const CHROME = `${process.env.LOCALAPPDATA}\\Google\\Chrome Dev\\Application\\chrome.exe`;
const PORT = 9223;

function argValue(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const url = process.argv[2];
if (!url) {
  process.stderr.write('用法：node parity/page-probe.mjs <url> [--seconds 60]\n');
  process.exit(2);
}
const seconds = Number(argValue('seconds', '60'));
const shot = argValue('shot');
const sendText = argValue('send');
const hover = argValue('hover');

const profile = `D:\\opendesign-lite\\logs\\chrome-probe-${process.pid}`;
try {
  rmSync(profile, { recursive: true, force: true });
} catch {
  /* 上一次的 chrome 可能还占着目录；用独立目录名避开。 */
}

const browser = spawn(
  CHROME,
  [
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    `--user-data-dir=${profile}`,
    `--remote-debugging-port=${PORT}`,
    '--window-size=1440,900',
    url,
  ],
  { stdio: 'ignore' },
);

let wsUrl;
for (let attempt = 0; attempt < 40 && !wsUrl; attempt++) {
  await delay(250);
  try {
    const response = await fetch(`http://127.0.0.1:${PORT}/json/list`);
    const targets = await response.json();
    const page = targets.find((target) => target.type === 'page' && target.url !== 'about:blank');
    wsUrl = page?.webSocketDebuggerUrl;  } catch {
    /* 端口还没起来 */
  }
}
if (!wsUrl) {
  process.stderr.write('拿不到 CDP 页面目标\n');
  browser.kill();
  process.exit(2);
}

const socket = new WebSocket(wsUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener('open', resolve, { once: true });
  socket.addEventListener('error', reject, { once: true });
});

let nextId = 0;
const pending = new Map();
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify({ id, method, params }));
  });

const events = [];
socket.addEventListener('message', (event) => {
  const payload = JSON.parse(event.data);
  if (payload.id && pending.has(payload.id)) {
    const { resolve, reject } = pending.get(payload.id);
    pending.delete(payload.id);
    payload.error ? reject(new Error(payload.error.message)) : resolve(payload.result);
    return;
  }
  events.push(payload);
});

await send('Runtime.enable');
await send('Log.enable');
await send('Page.enable');

// `--send <text>`：在输入框里输入并回车，复现「发一条消息」这条路。
// 白屏通常是交互后才出现的，只观察初始加载看不到。
if (hover) {
  await delay(6000);
  // 对每个匹配元素依次悬停，把 tooltip 层真正跑起来（白屏的嫌疑路径之一）。
  const targets = await send('Runtime.evaluate', {
    expression: `(() => Array.from(document.querySelectorAll(${JSON.stringify(hover)})).slice(0, 6).map((el) => { const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; }).filter((p) => p.x > 0 && p.y > 0))()`,
    returnByValue: true,
  });
  for (const point of targets.result.value ?? []) {
    await send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x: Math.round(point.x),
      y: Math.round(point.y),
      button: 'none',
    });
    await delay(700);
  }
  process.stdout.write(`已悬停 ${(targets.result.value ?? []).length} 个元素\n`);
}

if (sendText) {
  await delay(6000);
  await send('Runtime.evaluate', {
    expression: `document.querySelector('[data-testid="chat-composer-input"]')?.focus()`,
  });
  await delay(400);
  await send('Input.insertText', { text: sendText });
  await delay(400);
  for (const type of ['keyDown', 'keyUp']) {
    await send('Input.dispatchKeyEvent', {
      type,
      key: 'Enter',
      code: 'Enter',
      windowsVirtualKeyCode: 13,
      nativeVirtualKeyCode: 13,
    });
  }
  process.stdout.write(`已发送：${sendText}\n`);
}

const problems = [];
const noise = [];
const started = Date.now();
let lastAlive = null;

while (Date.now() - started < seconds * 1000) {
  await delay(2000);
  let state;
  try {
    const result = await send('Runtime.evaluate', {
      expression: `(() => {
        const html = document.documentElement;
        const text = (document.body?.innerText ?? '').trim();
        return {
          mounted: html.getAttribute('data-od-app-mounted') === '1',
          url: location.pathname,
          textLength: text.length,
          head: text.slice(0, 60),
          bodyChildren: document.body?.children.length ?? 0,
        };
      })()`,
      returnByValue: true,
    });
    state = result.result.value;
  } catch (error) {
    state = { error: String(error) };
  }
  const alive = Boolean(state?.mounted) && (state?.textLength ?? 0) > 10;
  const line = `t+${Math.round((Date.now() - started) / 1000)}s mounted=${state?.mounted} text=${state?.textLength} children=${state?.bodyChildren} path=${state?.url}`;
  process.stdout.write(`${alive ? 'ALIVE' : 'BLANK'} ${line}\n`);
  if (lastAlive === true && !alive) {
    problems.push(`白屏发生在 ${line}`);
    if (shot) {
      const capture = await send('Page.captureScreenshot', { format: 'png' });
      writeFileSync(shot, Buffer.from(capture.data, 'base64'));
      process.stdout.write(`已截图 ${shot}\n`);
    }
  }
  lastAlive = alive;
  if (state?.head) process.stdout.write(`      正文开头：${state.head.replace(/\n/g, ' ')}\n`);
}

for (const event of events) {
  if (event.method === 'Runtime.exceptionThrown') {
    const detail = event.params.exceptionDetails;
    problems.push(
      `异常：${detail.exception?.description ?? detail.text}\n    位置：${detail.url ?? '(inline)'}:${detail.lineNumber}`,
    );
  }
  if (event.method === 'Log.entryAdded' && event.params.entry.level === 'error') {
    const entry = event.params.entry;
    // 资源 4xx/5xx 不算崩溃，单独归为噪声（大量 501 会淹没真正的异常）。
    const isResource = /Failed to load resource/.test(entry.text ?? '');
    (isResource ? noise : problems).push(
      `${isResource ? '资源加载失败' : 'console.error'}：${entry.text} (${entry.url ?? ''})`,
    );
  }
  if (event.method === 'Runtime.consoleAPICalled' && event.params.type === 'error') {
    problems.push(
      `console.error：${event.params.args.map((arg) => arg.value ?? arg.description ?? '').join(' ')}`,
    );
  }
}

process.stdout.write(`\n== 结论 ==\n`);
if (shot) {
  // 末尾固定截一张，便于人工核对页面到底长什么样（不只依赖白屏跳变）。
  const capture = await send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(shot, Buffer.from(capture.data, 'base64'));
  process.stdout.write(`已截图 ${shot}\n`);
}
if (problems.length === 0) {
  process.stdout.write('未捕获异常/白屏：无\n');
} else {
  for (const problem of problems.slice(0, 20)) process.stdout.write(`${problem}\n`);
}
if (noise.length > 0) {
  const unique = [...new Set(noise)];
  process.stdout.write(`\n资源加载失败（不致命，共 ${unique.length} 种）：\n`);
  for (const line of unique.slice(0, 10)) process.stdout.write(`  ${line}\n`);
}

socket.close();
browser.kill();
try {
  execFileSync('taskkill', ['/PID', String(browser.pid), '/T', '/F'], { stdio: 'ignore' });
} catch {
  /* 已经退出 */
}
process.exitCode = problems.length === 0 ? 0 : 1;
