// 运行时成本对比：同一件事（返回 {"projects":[]}）在 Rust / Node / Bun 下的
// 冷启动、常驻内存、串行 200 次请求耗时。
//
//   node parity/bench-runtimes.mjs
//
// 口径：
// * 冷启动 = spawn → 首次 200；
// * RSS = 稳定后进程内存（Windows tasklist，其他平台 ps）；
// * 串行 200 次 = 单连接顺序请求，反映单请求固定开销（不含并发吞吐）。
//
// 注意：这里比的是**最小服务**。上游 daemon 装载 31 万行 TS、sqlite 原生绑定与
// 数十个模块，真实差距只会比这个大——但本脚本不假装量到了它。
import { spawn, execSync } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { binaryPath } from './lib/identity.mjs';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';

const PORT = 7481;
const REQUESTS = 200;

const nodeServer = `
const http = require('node:http');
const body = JSON.stringify({ projects: [] });
http.createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'application/json; charset=utf-8' });
  res.end(body);
}).listen(${PORT}, '127.0.0.1');
`;

const bunServer = `
const body = JSON.stringify({ projects: [] });
Bun.serve({
  hostname: '127.0.0.1',
  port: ${PORT},
  fetch() {
    return new Response(body, { headers: { 'content-type': 'application/json; charset=utf-8' } });
  },
});
`;

mkdirSync('tmp-bench', { recursive: true });
writeFileSync('tmp-bench/node-server.cjs', nodeServer);
writeFileSync('tmp-bench/bun-server.ts', bunServer);

function rssMb(pid) {
  try {
    if (process.platform === 'win32') {
      const out = execSync(`tasklist /FI "PID eq ${pid}" /FO CSV /NH`, { encoding: 'utf8' });
      const match = out.match(/"([\d.,]+) K"/);
      return match ? Math.round(Number(match[1].replace(/[.,]/g, '')) / 1024) : null;
    }
    return Math.round(Number(execSync(`ps -o rss= -p ${pid}`, { encoding: 'utf8' }).trim()) / 1024);
  } catch {
    return null;
  }
}

async function measure(label, command, args) {
  const startedAt = performance.now();
  const child = spawn(command, args, { stdio: 'ignore' });
  let readyAt = null;
  for (let attempt = 0; attempt < 400; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${PORT}/api/projects`);
      if (response.ok) {
        readyAt = performance.now();
        break;
      }
    } catch {
      // 还没起来
    }
    await delay(25);
  }
  if (readyAt === null) {
    child.kill();
    return { label, error: '未在 10 秒内就绪' };
  }
  await delay(400);
  const memory = rssMb(child.pid);

  // 串行 200 次
  const loopStart = performance.now();
  for (let index = 0; index < REQUESTS; index += 1) {
    await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).text();
  }
  const loopMs = performance.now() - loopStart;

  // 并发 50 × 4 波 = 200 个请求，看吞吐与内存增长
  const beforeConcurrent = rssMb(child.pid);
  const concurrentStart = performance.now();
  for (let wave = 0; wave < 4; wave += 1) {
    await Promise.all(
      Array.from({ length: 50 }, () =>
        fetch(`http://127.0.0.1:${PORT}/api/projects`).then((response) => response.text()),
      ),
    );
  }
  const concurrentMs = performance.now() - concurrentStart;
  await delay(200);
  const afterConcurrent = rssMb(child.pid);

  child.kill();
  await delay(300);

  return {
    label,
    coldStartMs: Math.round(readyAt - startedAt),
    rssMb: memory,
    serial200Ms: Math.round(loopMs),
    perRequestMs: Math.round((loopMs / REQUESTS) * 100) / 100,
    concurrent200Ms: Math.round(concurrentMs),
    concurrentPerReqMs: Math.round((concurrentMs / REQUESTS) * 100) / 100,
    rssAfterConcurrentMb: afterConcurrent,
    rssGrowthMb: beforeConcurrent && afterConcurrent ? afterConcurrent - beforeConcurrent : null,
  };
}

const results = [];
const rustBinary = process.env.OD_SERVER_BIN ?? binaryPath('release');
const rust = await measure('Rust (odr, release)', rustBinary, [
  '--port',
  String(PORT),
  '--data',
  'data-bench-rt',
]);
results.push(rust);
const node = await measure('Node 24 (node:http)', 'node', ['tmp-bench/node-server.cjs']);
results.push(node);
const bun = await measure('Bun 1.4 (Bun.serve)', 'bun', ['tmp-bench/bun-server.ts']);
results.push(bun);

rmSync('data-bench-rt', { recursive: true, force: true });
rmSync('tmp-bench', { recursive: true, force: true });

process.stdout.write(`${JSON.stringify(results, null, 2)}\n`);

const pick = (label) => results.find((row) => row.label.startsWith(label));
const base = pick('Node');
if (base && rust.rssMb && base.rssMb) {
  process.stdout.write(
    `\n内存：Rust ${rust.rssMb} MB vs Node ${base.rssMb} MB（${(base.rssMb / rust.rssMb).toFixed(1)}×）\n`,
  );
  process.stdout.write(
    `冷启动：Rust ${rust.coldStartMs} ms vs Node ${base.coldStartMs} ms（${(base.coldStartMs / rust.coldStartMs).toFixed(1)}×）\n`,
  );
}
