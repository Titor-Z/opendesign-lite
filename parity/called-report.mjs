// 把前端真实调用汇总成 rust/CALLED.md。
//
//   node parity/called-report.mjs [--base http://127.0.0.1:7456]
//
// 关键设计：**以「现在探测的结果」为准，不以日志为准。**
// 采集日志是追加写的，昨天 501 的接口今天实现了，日志里那条旧记录仍然在——
// 上一版就是照日志统计，导致已实现的接口一直挂在「未实现」里。
//
// 所以流程是：
//   1. 从日志里取出「前端打过哪些 (method, path)」以及各自次数；
//   2. 对每条**立刻发一次真实请求**，看现在是什么状态；
//   3. 只把仍然 501 的列进「待实现」，其余归入「已实现 / 其他状态」。
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback;
};

const BASE = option('base', 'http://127.0.0.1:7456');
const LOG = 'logs/missing-calls.jsonl';
const OUT = 'rust/CALLED.md';

if (!existsSync(LOG)) {
  process.stdout.write('没有采集日志：先启动服务并走一遍前端。\n');
  process.exit(0);
}

// 1. 汇总日志里的调用次数（按 method + 路径前缀分组）
const counts = new Map();
const seen = new Map();
for (const line of readFileSync(LOG, 'utf8').split('\n')) {
  if (line.trim() === '') continue;
  let record;
  try {
    record = JSON.parse(line);
  } catch {
    continue;
  }
  const method = record.method ?? 'GET';
  const path = record.path ?? '';
  if (!path.startsWith('/api') && path !== '/favicon.ico') continue;
  const group = `${method} ${path.split('/').slice(0, 4).join('/')}`;
  counts.set(group, (counts.get(group) ?? 0) + 1);
  // 每条具体路径只保留一个样本用于探测（带参数的用实际值，能反映真实行为）。
  if (!seen.has(group)) seen.set(group, { method, path });
}

// 2. 逐条探测现在的结果
const stillMissing = [];
const implemented = [];
const other = [];

for (const [group, { method, path }] of seen) {
  let status = 0;
  try {
    const response = await fetch(`${BASE}${path}`, {
      method,
      headers: { 'content-type': 'application/json' },
      body: method === 'GET' || method === 'HEAD' ? undefined : '{}',
    });
    status = response.status;
    await response.arrayBuffer();
  } catch (error) {
    other.push({ group, status: 0, note: `探测失败：${error.message}` });
    continue;
  }
  const entry = { group, status, hits: counts.get(group) ?? 0, path, method };
  if (status === 501) stillMissing.push(entry);
  else if (status >= 200 && status < 300) implemented.push(entry);
  else other.push(entry);
}

stillMissing.sort((left, right) => right.hits - left.hits);
implemented.sort((left, right) => left.group.localeCompare(right.group));
other.sort((left, right) => right.hits - left.hits);

const rows = (list) =>
  list
    .map((entry) => `| \`${entry.group}\` | ${entry.hits} | ${entry.status} |`)
    .join('\n');

const body = `# 前端真实调用清单

由 \`node parity/called-report.mjs\` 生成：日志取自 \`logs/missing-calls.jsonl\`，
但**状态是现场探测出来的**（日志只提供"前端打过什么"）。

探测目标：${BASE}

## 仍然未实现（${stillMissing.length} 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
${rows(stillMissing) || '| （无） | | |'}

## 已实现（${implemented.length} 组）

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
${rows(implemented) || '| （无） | | |'}

## 其他状态（${other.length} 组）

非 2xx 且非 501：可能是参数不合法、需要鉴权，或探测方式不适用于该端点。

| 组 | 日志命中次数 | 现在状态 |
| --- | --- | --- |
${rows(other) || '| （无） | | |'}
`;

writeFileSync(OUT, body);
process.stdout.write(
  `written ${OUT}：待实现 ${stillMissing.length}，已实现 ${implemented.length}，其他 ${other.length}\n`,
);
