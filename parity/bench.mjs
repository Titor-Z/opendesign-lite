// 本机性能基线（步骤 22）：冷启动、常驻内存、静态产物加载、API 延迟。
//
//   node parity/bench.mjs
//
// 口径说明：
// * 冷启动 = spawn 到 /api/health 首次 200 的时间；
// * 常驻内存 = 稳定后进程 RSS（Windows 用 tasklist，其他平台用 ps）；
// * 首屏 = index.html + 入口 JS 的字节数与获取耗时（**不是**浏览器渲染时间，
//   渲染时间必须人眼看，机器上量不到，这条在 PERF.md 里写明）。
import { spawn, execSync } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync, statSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7471);
const DATA = 'data-bench';
const RUNS = 3;

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

function rssMb(pid) {
  try {
    if (process.platform === 'win32') {
      const out = execSync(`tasklist /FI "PID eq ${pid}" /FO CSV /NH`, { encoding: 'utf8' });
      const match = out.match(/"([\d.,]+) K"/);
      return match ? Number(match[1].replace(/[.,]/g, '')) / 1024 : null;
    }
    const out = execSync(`ps -o rss= -p ${pid}`, { encoding: 'utf8' }).trim();
    return Number(out) / 1024;
  } catch {
    return null;
  }
}

const rows = [];

for (let run = 1; run <= RUNS; run += 1) {
  const startedAt = performance.now();
  const server = spawn(binaryPath(), ['--port', String(PORT), '--data', DATA, '--seed'], {
    stdio: 'ignore',
  });
  let readyAt = null;
  for (let attempt = 0; attempt < 200; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${PORT}/api/health`);
      if (response.ok) {
        readyAt = performance.now();
        break;
      }
    } catch {
      // 还没起来。
    }
    await delay(50);
  }
  if (readyAt === null) throw new Error('服务未在 10 秒内就绪');

  await delay(500);
  const memory = rssMb(server.pid);

  const apiStart = performance.now();
  await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).text();
  const apiMs = performance.now() - apiStart;

  const indexStart = performance.now();
  const index = await (await fetch(`http://127.0.0.1:${PORT}/`)).text();
  const indexMs = performance.now() - indexStart;
  const entry = /src="(\/assets\/[^"]+\.js)"/.exec(index)?.[1];
  const entryStart = performance.now();
  const entryBody = entry ? await (await fetch(`http://127.0.0.1:${PORT}${entry}`)).text() : '';
  const entryMs = performance.now() - entryStart;

  rows.push({
    run,
    coldStartMs: Math.round(readyAt - startedAt),
    rssMb: memory === null ? null : Math.round(memory),
    apiProjectsMs: Math.round(apiMs * 10) / 10,
    indexMs: Math.round(indexMs * 10) / 10,
    entryJsKb: Math.round(entryBody.length / 1024),
    entryMs: Math.round(entryMs),
  });

  server.kill();
  await delay(300);
}

rmSync(DATA, { recursive: true, force: true });

// 产物总体积（与体积预算有关）。
let distBytes = 0;
let distFiles = 0;
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const stat = statSync(full);
    if (stat.isDirectory()) walk(full);
    else {
      distBytes += stat.size;
      distFiles += 1;
    }
  }
};
try {
  walk('web-vite/dist');
} catch {
  // 没构建就跳过。
}

const average = (key) => {
  const values = rows.map((row) => row[key]).filter((value) => typeof value === 'number');
  return values.length === 0 ? null : Math.round(values.reduce((sum, v) => sum + v, 0) / values.length);
};

process.stdout.write(`${JSON.stringify({ runs: rows, averages: {
  coldStartMs: average('coldStartMs'),
  rssMb: average('rssMb'),
  apiProjectsMs: average('apiProjectsMs'),
  indexMs: average('indexMs'),
  entryMs: average('entryMs'),
}, dist: { files: distFiles, mb: Math.round((distBytes / 1048576) * 10) / 10 } }, null, 2)}\n`);
