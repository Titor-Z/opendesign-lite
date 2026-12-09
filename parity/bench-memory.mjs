// 内存基线（本项目的主指标）：不同负载下进程常驻内存怎么变。
//
//   node parity/bench-memory.mjs
//
// 为什么单独一个脚本：`tasklist` 出的 KB 数在并发时会抖动，这里用
// PowerShell 的 `WorkingSet64` 取精确字节，并记录「峰值 / 结束后回落」。
//
// 四个场景，逐个看内存：
//   1. 空闲（刚起来）
//   2. 200 次串行 API
//   3. 50 并发 × 3 波 拉取入口 JS（6.76 MB）—— 静态大文件
//   4. 空闲 3 秒后回落情况
import { spawn, execSync } from 'node:child_process';
import { setTimeout as delay } from 'node:timers/promises';
import { mkdirSync, rmSync } from 'node:fs';

import { binaryPath } from './lib/identity.mjs';

const PORT = Number(process.env.PORT ?? 7491);
const DATA = 'data-bench-mem';
const BIN = process.env.OD_SERVER_BIN ?? binaryPath('release');

rmSync(DATA, { recursive: true, force: true });
mkdirSync(DATA, { recursive: true });

function workingSetMb(pid) {
  try {
    const out = execSync(
      `powershell -NoProfile -Command "(Get-Process -Id ${pid}).WorkingSet64"`,
      { encoding: 'utf8' },
    ).trim();
    const bytes = Number(out);
    return Number.isFinite(bytes) ? Math.round((bytes / 1048576) * 10) / 10 : null;
  } catch {
    return null;
  }
}

const server = spawn(BIN, ['--port', String(PORT), '--data', DATA, '--seed'], { stdio: 'ignore' });

const samples = [];
const sample = (label) => {
  const mb = workingSetMb(server.pid);
  const previous = samples.at(-1);
  const delta = previous?.mb != null && mb != null ? Math.round((mb - previous.mb) * 10) / 10 : null;
  samples.push({ label, mb, delta });
  process.stdout.write(`${label.padEnd(28)} ${String(mb).padStart(7)} MB${delta === null ? '' : `   Δ ${delta >= 0 ? '+' : ''}${delta}`}\n`);
  return mb;
};

try {
  for (let attempt = 0; attempt < 200; attempt += 1) {
    try {
      if ((await fetch(`http://127.0.0.1:${PORT}/api/health`)).ok) break;
    } catch {
      // 还没起来
    }
    await delay(50);
  }
  await delay(500);
  sample('1. 空闲');

  for (let index = 0; index < 200; index += 1) {
    await (await fetch(`http://127.0.0.1:${PORT}/api/projects`)).text();
  }
  sample('2. 200 次串行 API');

  // 找出入口 JS
  const index = await (await fetch(`http://127.0.0.1:${PORT}/`)).text();
  const entry = /src="(\/assets\/[^"]+\.js)"/.exec(index)?.[1];
  if (!entry) throw new Error('找不到入口 JS');

  const before = sample('3a. 拉静态前的基线');
  for (let wave = 0; wave < 3; wave += 1) {
    await Promise.all(
      Array.from({ length: 50 }, () =>
        fetch(`http://127.0.0.1:${PORT}${entry}`).then((response) => response.arrayBuffer()),
      ),
    );
  }
  const peak = sample('3b. 50 并发 ×3 拉 6.76MB');

  await delay(3000);
  const settled = sample('4. 空闲 3 秒后');

  const body = {
    binary: BIN,
    entrySizeMb: Math.round(((await (await fetch(`http://127.0.0.1:${PORT}${entry}`)).arrayBuffer()).byteLength / 1048576) * 10) / 10,
    samples,
    spikeMb: peak != null && before != null ? Math.round((peak - before) * 10) / 10 : null,
    retainedMb: settled != null && before != null ? Math.round((settled - before) * 10) / 10 : null,
  };
  process.stdout.write(`\n${JSON.stringify(body, null, 2)}\n`);
  process.exitCode = body.spikeMb != null && body.spikeMb > 100 ? 2 : 0;
} finally {
  server.kill();
  await delay(300);
  rmSync(DATA, { recursive: true, force: true });
}
