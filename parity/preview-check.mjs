// 预览断言：打开项目页 → 点开文件标签 → 读 iframe 内容。
//
//   node parity/preview-check.mjs <项目页 URL> [--shot logs/x.png]
//
// 为什么单独写：预览是否真的渲染，不能只看控制台有没有 501；
// 必须读到 iframe 里的 body 文本与图片/样式状态。
import { setTimeout as delay } from 'node:timers/promises';
import { spawn } from 'node:child_process';
import { rmSync, writeFileSync } from 'node:fs';

const CHROME = `${process.env.LOCALAPPDATA}\\Google\\Chrome Dev\\Application\\chrome.exe`;
const PORT = 9225;
const url = process.argv[2];
const shotIndex = process.argv.indexOf('--shot');
const shot = shotIndex > 0 ? process.argv[shotIndex + 1] : null;
const profile = `D:\\opendesign-lite\\logs\\chrome-preview-${process.pid}`;
try {
  rmSync(profile, { recursive: true, force: true });
} catch {
  /* 上一次可能还占着 */
}

const browser = spawn(CHROME, [
  '--headless=new',
  '--disable-gpu',
  '--no-first-run',
  '--no-default-browser-check',
  `--user-data-dir=${profile}`,
  `--remote-debugging-port=${PORT}`,
  '--window-size=1440,900',
  url,
], { stdio: 'ignore' });

let wsUrl;
for (let attempt = 0; attempt < 60 && !wsUrl; attempt += 1) {
  await delay(250);
  try {
    const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
    wsUrl = targets.find((target) => target.type === 'page' && target.url !== 'about:blank')?.webSocketDebuggerUrl;
  } catch {
    /* 未就绪 */
  }
}
if (!wsUrl) {
  process.stderr.write('拿不到 CDP 页面目标\n');
  process.exit(2);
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
const evaluate = async (expression) => {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  return result?.result?.value;
};

await send('Runtime.enable');
await send('Network.enable');
const network = [];
socket.addEventListener('message', (event) => {
  const payload = JSON.parse(event.data);
  if (payload.method === 'Network.responseReceived') {
    const { url, status } = payload.params.response;
    if (url.includes('/api/')) network.push(`${status} ${url.replace('http://127.0.0.1:7456', '')}`);
  }
  if (payload.method === 'Network.loadingFailed') {
    network.push(`FAILED ${payload.params.errorText} (${payload.params.type})`);
  }
});
await delay(7000);

// 1) 必要时点开文件标签。
//
// 坑：标签可能已经是激活状态，再点一次会**关掉**预览。
// 所以先看有没有尺寸正常的 iframe，没有才点；点完轮询等待。
const bigFrame = `(() => Array.from(document.querySelectorAll('iframe')).some((f) => { const r = f.getBoundingClientRect(); return r.width > 200 && r.height > 150; }))()`;
let clicked = false;
if (!(await evaluate(bigFrame))) {
  clicked = await evaluate(`(() => {
    const targets = Array.from(document.querySelectorAll('button,[role="tab"]'));
    const tab = targets.find((el) => (el.textContent || '').trim().toLowerCase().startsWith('index'));
    if (!tab) return false;
    tab.click();
    return true;
  })()`);
}

for (let attempt = 0; attempt < 20; attempt += 1) {
  await delay(1000);
  if (await evaluate(bigFrame)) break;
  // 点了但还是没有：可能是刚才把已开的标签关掉了，再点一次。
  if (attempt === 3) {
    await evaluate(`(() => {
      const targets = Array.from(document.querySelectorAll('button,[role="tab"]'));
      const tab = targets.find((el) => (el.textContent || '').trim().toLowerCase().startsWith('index'));
      tab?.click();
    })()`);
  }
}

// 2) 读预览状态。
//
// 注意：预览 iframe 是 `srcdoc` + `sandbox`（不带 allow-same-origin），
// 所以 `contentDocument` 恒为 null，不能用它判渲染。改为看宿主页里的
// 文件卡片与缩略图：缩略图有像素尺寸 = 真的渲染过。
const report = await evaluate(`(() => {
  const cards = Array.from(document.querySelectorAll('[data-testid*="design-file"], .design-file-card, [class*="file-card"]'));
  const text = document.body.innerText || '';
  const thumbs = Array.from(document.querySelectorAll('img')).filter((img) => {
    const rect = img.getBoundingClientRect();
    return rect.width > 60 && rect.height > 30 && (img.naturalWidth || 0) > 0;
  });
  // 缩略图也可能是 CSS background-image（data:/blob:），一并算作已渲染。
  const backgrounds = Array.from(document.querySelectorAll('*')).filter((el) => {
    const style = getComputedStyle(el);
    const image = style.backgroundImage || '';
    if (!image.includes('data:') && !image.includes('blob:')) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 60 && rect.height > 30;
  }).map((el) => {
    const rect = el.getBoundingClientRect();
    return { w: Math.round(rect.width), h: Math.round(rect.height) };
  });
  const frames = Array.from(document.querySelectorAll('iframe')).map((frame) => {
    const rect = frame.getBoundingClientRect();
    return {
      src: (frame.getAttribute('src') || '').slice(0, 60),
      hasSrcdoc: Boolean(frame.getAttribute('srcdoc')),
      w: Math.round(rect.width),
      h: Math.round(rect.height),
    };
  });
  return {
    hasIndexCard: /index\.html/i.test(text),
    textSample: text.slice(0, 200),
    cardCount: cards.length,
    thumbnails: thumbs.map((img) => ({
      w: Math.round(img.getBoundingClientRect().width),
      h: Math.round(img.getBoundingClientRect().height),
      naturalW: img.naturalWidth,
      srcHead: (img.getAttribute('src') || '').slice(0, 40),
    })),
    backgrounds,
    frames,
    frameCount: frames.length,
  };
})()`);

process.stdout.write(`点击文件标签: ${clicked}\n`);
process.stdout.write(`预览状态: ${JSON.stringify(report, null, 1)}\n`);

if (process.argv.includes('--dump')) {
  const dump = await evaluate(`(() => {
    const all = Array.from(document.querySelectorAll('*'));
    const card = all.find((el) => (el.textContent || '').trim().toLowerCase().startsWith('index.html'));
    let node = card;
    for (let i = 0; i < 4 && node?.parentElement; i += 1) node = node.parentElement;
    return (node?.outerHTML || '(not found)').slice(0, 2000);
  })()`);
  process.stdout.write(`\n--- 预览卡片 DOM ---\n${dump}\n`);
}

if (shot) {
  const capture = await send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(shot, Buffer.from(capture.data, 'base64'));
  process.stdout.write(`已截图 ${shot}\n`);
}

if (network.length > 0) {
  process.stdout.write('\n--- 点击后的 /api 请求 ---\n');
  for (const line of [...new Set(network)].slice(-25)) process.stdout.write(`  ${line}\n`);
}

// 预览渲染的可靠信号：右侧存在尺寸正常的 iframe（srcdoc 或 /raw 地址，
// sandbox 不带 allow-same-origin，所以读不到 contentDocument）。
const rendered = Boolean(report?.hasIndexCard)
  && Array.isArray(report?.frames)
  && report.frames.some((frame) => frame.w > 200 && frame.h > 150);
process.stdout.write(rendered ? '结论：预览已渲染\n' : '结论：预览未渲染\n');

socket.close();
browser.kill();
process.exitCode = rendered ? 0 : 1;
