// 录一段真实的 `pi --mode rpc` 会话，作为事件映射与 golden 的真值。
//
//   node parity/record-pi.mjs [--model XingChenAGI/Xing4.1-Preview] [--prompt "say hi"]
//
// 输出：parity/pi-session.jsonl（逐行一个原始事件）+ parity/pi-session.meta.json
// 过程日志走 stderr，stdout 只写统计，方便重定向。
import { spawn } from 'node:child_process';
import { createWriteStream, writeFileSync } from 'node:fs';

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback;
};

const MODEL = option('model', 'XingChenAGI/Xing4.1-Preview');
const PROMPT = option('prompt', 'Reply with exactly: OK');
const TIMEOUT_MS = Number(option('timeout', '120000'));
const OUT = option('out', 'parity/pi-session.jsonl');
const META = OUT.replace(/\.jsonl$/, '.meta.json');

const childArgs = ['--mode', 'rpc'];
if (MODEL !== 'default') childArgs.push('--model', MODEL);

process.stderr.write(`spawn: pi ${childArgs.join(' ')}\n`);

// Windows 上 PATH 里的 pi 是 .cmd 壳，Node 的 spawn 在 shell:false 下跑不了它。
// 直接调它的真实入口：pi.cmd 里那行是 `node pi-launcher.js %*`。
const PI_LAUNCHER =
  process.env.PI_LAUNCHER ??
  `${process.env.USERPROFILE}/.pi/agent/bin/pi-launcher.js`;
const NODE_BIN = process.env.PI_NODE ?? 'node';
const child = spawn(NODE_BIN, [PI_LAUNCHER, ...childArgs], {
  stdio: ['pipe', 'pipe', 'pipe'],
  shell: false,
});

child.on('error', (error) => {
  process.stderr.write(`spawn 失败：${error.message}\n`);
  process.exit(1);
});

const out = createWriteStream(OUT);
const events = [];
let stderrText = '';

child.stderr.on('data', (chunk) => {
  stderrText += chunk.toString();
});

let buffer = '';
child.stdout.on('data', (chunk) => {
  buffer += chunk.toString();
  let index = buffer.indexOf('\n');
  while (index >= 0) {
    const line = buffer.slice(0, index).trim();
    buffer = buffer.slice(index + 1);
    if (line !== '') {
      out.write(`${line}\n`);
      events.push(line);
    }
    index = buffer.indexOf('\n');
  }
});

const startedAt = Date.now();
const requestId = `rec-${startedAt}`;
// 上游 RPC 命令形状：{"id":…,"type":…,…params}
// 上游 session.ts 的 sendPromptCommand：字段名是 `message`，不是 `prompt`。
// 写成 `prompt` 时 pi 会在内部对 undefined 调 startsWith，返回 success:false。
const command = JSON.stringify({ id: requestId, type: 'prompt', message: PROMPT });
child.stdin.write(`${command}\n`);
process.stderr.write(`stdin: ${command}\n`);

const finish = (reason) => {
  out.end();
  writeFileSync(
    META,
    `${JSON.stringify(
      {
        model: MODEL,
        prompt: PROMPT,
        command,
        reason,
        durationMs: Date.now() - startedAt,
        eventCount: events.length,
        types: [...new Set(events.map((line) => {
          try {
            return JSON.parse(line).type ?? '(no type)';
          } catch {
            return '(invalid json)';
          }
        }))],
        stderrTail: stderrText.slice(-4000),
      },
      null,
      2,
    )}\n`,
  );
  process.stdout.write(`事件 ${events.length} 条 → ${OUT}（${reason}）\n`);
  try {
    child.kill();
  } catch {
    // 进程可能已经退出。
  }
};

const timer = setTimeout(() => finish('timeout'), TIMEOUT_MS);
child.on('exit', (code, signal) => {
  clearTimeout(timer);
  finish(`exit code=${code} signal=${signal}`);
});
