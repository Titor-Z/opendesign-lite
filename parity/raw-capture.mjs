// 手工录制上游 `/api/projects/:id/raw/*` 的真实行为。
//
//   node parity/raw-capture.mjs
//
// 为什么不用 `app record`：它给的是“干净库”，里面没有项目与文件，而 `/raw/`
// 的行为恰恰依赖「文件存在 / 不存在 / 被条件请求 / 被 Range 请求」这些分支。
// 这个脚本起一个**上游 daemon**（临时数据目录），建项目、写样本文件，
// 再把每个请求的「状态码 + 关键响应头 + body 的 sha256」存成 fixture。
//
// 样本覆盖：
//   probe.html                 自包含单文件
//   multi/index.html           相对引用 ./style.css / ./img.svg（多文件）
//   vite/index.html            Vite dev 入口（含 /src/main.tsx）
//   vite/dist/index.html       dist 版本（上游应改送它，并重写 /assets/）
//
// 输出：spec/cases/http/raw-<name>.json
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import { join } from 'node:path';

const REPO = 'D:/opendesign-lite';
const UPSTREAM = 'D:/open-design';
const NODE = 'C:/Users/fools/AppData/Local/pi-node/current/node.exe';
const PORT = 7463;
const DATA = join(REPO, 'tmp-raw-capture');
const OUT = join(REPO, 'spec/cases/http');
const PROJECT = 'raw-probe';

const FILES = {
  'probe.html': '<!doctype html><html><head><title>Probe</title></head><body><h1 id="ok">probe</h1></body></html>',
  'multi/index.html':
    '<!doctype html><html><head><title>Multi</title><link rel="stylesheet" href="./style.css"></head><body><div class="box">multi</div><img src="./img.svg" alt="dot"></body></html>',
  'multi/style.css': '.box { color: rgb(1, 2, 3); }',
  'multi/img.svg': '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#abc"/></svg>',
  'vite/index.html':
    '<!doctype html><html><head><title>Vite</title><script type="module" src="/src/main.tsx"></script></head><body><div id="root"></div></body></html>',
  'vite/dist/index.html':
    '<!doctype html><html><head><title>Vite dist</title><script type="module" crossorigin src="/assets/app-abc123.js"></script><link rel="stylesheet" href="/assets/app-def456.css"></head><body><div id="root">dist</div></body></html>',
  'vite/dist/assets/app-abc123.js': 'console.log("dist");',
  'vite/dist/assets/app-def456.css': 'body{background:#fff}',
};

const sha256 = (buffer) => createHash('sha256').update(buffer).digest('hex');

const INTERESTING_HEADERS = [
  'content-type',
  'cache-control',
  'etag',
  'last-modified',
  'accept-ranges',
  'content-range',
  'access-control-allow-origin',
];

function startDaemon() {
  return spawn(
    NODE,
    [join(UPSTREAM, 'apps/daemon/dist/cli.js'), 'daemon', 'start', '--headless', '--serve-web', '--port', String(PORT)],
    {
      env: { ...process.env, OD_DATA_DIR: DATA },
      stdio: 'ignore',
      cwd: UPSTREAM,
    },
  );
}

async function waitReady() {
  for (let attempt = 0; attempt < 120; attempt++) {
    await delay(500);
    try {
      const response = await fetch(`http://127.0.0.1:${PORT}/api/health`);
      if (response.ok) return true;
    } catch {
      /* 还没起来 */
    }
  }
  return false;
}

async function capture(name, path, init = {}) {
  const response = await fetch(`http://127.0.0.1:${PORT}${path}`, init);
  const buffer = Buffer.from(await response.arrayBuffer());
  const headers = {};
  for (const key of INTERESTING_HEADERS) {
    const value = response.headers.get(key);
    if (value !== null) headers[key] = value;
  }
  const record = {
    name,
    request: { method: init.method ?? 'GET', path, headers: init.headers ?? null },
    status: response.status,
    headers,
    bodyBytes: buffer.length,
    bodySha256: sha256(buffer),
    // 便于人工核对内容（过长截断）。
    bodyHead: buffer.toString('utf8').slice(0, 400),
  };
  writeFileSync(join(OUT, `raw-${name}.json`), `${JSON.stringify(record, null, 2)}\n`, 'utf8');
  process.stdout.write(`${String(response.status).padEnd(4)} ${name}\n`);
  return record;
}

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });
const daemon = startDaemon();

try {
  if (!(await waitReady())) throw new Error('上游 daemon 未能就绪');

  const created = await fetch(`http://127.0.0.1:${PORT}/api/projects`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: PROJECT, name: 'Raw probe' }),
  });
  process.stdout.write(`create project: ${created.status} ${(await created.text()).slice(0, 120)}\n`);
  if (!created.ok) throw new Error('上游建项目失败，无法录制 /raw/ 成功路径');

  const root = join(DATA, 'projects', PROJECT);
  for (const [relative, content] of Object.entries(FILES)) {
    const target = join(root, relative);
    mkdirSync(join(target, '..'), { recursive: true });
    writeFileSync(target, content, 'utf8');
  }

  const base = `/api/projects/${PROJECT}/raw`;

  await capture('file', `${base}/probe.html`);
  // 条件请求：先拿 ETag，再带 If-None-Match 请求。
  const first = await capture('conditional-first', `${base}/probe.html`);
  if (first.headers.etag) {
    await capture('conditional-second', `${base}/probe.html`, {
      headers: { 'if-none-match': first.headers.etag },
    });
  }
  // If-Modified-Since（秒级）
  if (first.headers['last-modified']) {
    await capture('conditional-ims', `${base}/probe.html`, {
      headers: { 'if-modified-since': first.headers['last-modified'] },
    });
  }
  await capture('range', `${base}/probe.html`, { headers: { range: 'bytes=0-9' } });
  await capture('missing-file', `${base}/nope.html`);
  await capture('traversal', `${base}/../../etc/passwd`);
  await capture('cors-null', `${base}/probe.html`, { headers: { origin: 'null' } });

  // 多文件：相对引用的三个资源都要能单独拿到。
  await capture('multi-html', `${base}/multi/index.html`);
  await capture('multi-css', `${base}/multi/style.css`);
  await capture('multi-svg', `${base}/multi/img.svg`);

  // Vite：入口 HTML 是否被换成 dist 版本（关键行为）。
  await capture('vite-entry', `${base}/vite/index.html`);
  await capture('vite-dist-html', `${base}/vite/dist/index.html`);

  // 未知项目（app record 也能录，这里一起存便于比对）。
  await capture('unknown-project', '/api/projects/no-such-project/raw/probe.html');
} finally {
  daemon.kill();
  try {
    rmSync(DATA, { recursive: true, force: true });
  } catch {
    /* Windows 上可能还有句柄，留给人清理 */
  }
}
