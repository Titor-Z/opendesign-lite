// 把 418 条路由切成可并行的批次。
//
//   node batches.mjs > batches.json
//
// 切法：按第二个路径段分域（`/api/projects`、`/api/design-systems`…），
// 域内再按方法分批，每批不超过上限。批次编号 C01、C02…，顺序按「读先写后」排：
// GET 批在前，写方法在后——读接口没有副作用，影子对跑最容易先钉死。
import { readFileSync } from 'node:fs';

const routes = JSON.parse(readFileSync('routes.json', 'utf8')).routes;
const MAX_PER_BATCH = Number(process.argv[2] ?? 12);

function domain(path) {
  const segments = path.split('/').filter(Boolean);
  if (segments[0] === 'api' && segments.length > 1) return `/${segments[0]}/${segments[1]}`;
  return `/${segments[0] ?? ''}`;
}

const READ = new Set(['GET']);
const groups = new Map();
for (const route of routes) {
  const key = domain(route.path);
  const bucket = groups.get(key) ?? { read: [], write: [] };
  (READ.has(route.method) ? bucket.read : bucket.write).push(route);
  groups.set(key, bucket);
}

const order = [...groups.entries()].sort((left, right) => {
  const size = (entry) => entry[1].read.length * 2 + entry[1].write.length;
  return size(right) - size(left);
});

const batches = [];
for (const [name, bucket] of order) {
  for (const [kind, list] of [
    ['read', bucket.read],
    ['write', bucket.write],
  ]) {
    for (let index = 0; index < list.length; index += MAX_PER_BATCH) {
      const slice = list.slice(index, index + MAX_PER_BATCH);
      if (slice.length === 0) continue;
      batches.push({
        id: `C${String(batches.length + 1).padStart(2, '0')}`,
        domain: name,
        kind,
        size: slice.length,
        routes: slice.map((route) => `${route.method} ${route.path}`),
      });
    }
  }
}

process.stdout.write(
  `${JSON.stringify(
    {
      total: routes.length,
      batchCount: batches.length,
      maxPerBatch: MAX_PER_BATCH,
      batches,
    },
    null,
    2,
  )}\n`,
);
