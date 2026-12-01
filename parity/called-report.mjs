// 把前端真实调用（含未实现的 501）汇总成 rust/CALLED.md。
//
//   node parity/called-report.mjs
//
// 输入：`logs/missing-calls.jsonl`（od-server 的采集日志，一行一个请求）。
// 输出：`rust/CALLED.md`——按路径前缀分组、按次数排序，这就是"该实现哪些路由"
// 的唯一真实清单，取代按字母猜的批次表。
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const LOG = 'logs/missing-calls.jsonl';
const OUT = 'rust/CALLED.md';
const IMPLEMENTED = [
  'GET /api/projects',
  'GET /api/projects/:id',
  'GET /api/projects/:id/conversations',
  'GET /api/projects/:projectId/critique/:runId/artifact',
  'POST /api/projects/:projectId/critique/:runId/interrupt',
];

/** 把 /api/projects/abc/conversations/xyz 归到 /api/projects/:id/conversations/:cid 这类前缀。 */
function group(method, path) {
  return method + ' ' + path.split('/').slice(0, 4).join('/');
}

if (!existsSync(LOG)) {
  process.stdout.write(
    '还没有采集日志。先启动服务并打开前端，走一遍主路径（首页 → 项目 → 消息 → 设置），再运行本脚本。\n',
  );
  process.exit(0);
}

const counts = new Map();
for (const line of readFileSync(LOG, 'utf8').split('\n')) {
  if (line.trim() === '') continue;
  let record;
  try {
    record = JSON.parse(line);
  } catch {
    continue;
  }
  const key = group(record.method, record.path);
  counts.set(key, (counts.get(key) ?? 0) + 1);
}

const rows = [...counts.entries()].sort((left, right) => right[1] - left[1]);
const total = rows.reduce((sum, entry) => sum + entry[1], 0);

const body = [
  '# 前端真实调用清单',
  '',
  '由 `node parity/called-report.mjs` 根据 `logs/missing-calls.jsonl` 生成。',
  '**这是实现顺序的唯一依据**：只做这里出现的路由，不做的域不碰。',
  '',
  '## 已实现',
  '',
  ...IMPLEMENTED.map((route) => '- ' + route),
  '',
  '## 前端调用过但尚未实现（' + rows.length + ' 组 / ' + total + ' 次）',
  '',
  '| 组 | 次数 |',
  '| --- | --- |',
  ...rows.map(([key, count]) => '| `' + key + '` | ' + count + ' |'),
  '',
].join('\n');

writeFileSync(OUT, body);
process.stdout.write('written ' + OUT + '（' + rows.length + ' 组 / ' + total + ' 次）\n');
