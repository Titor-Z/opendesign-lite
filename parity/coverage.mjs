// 路由覆盖率：上游有多少条路由，我们实现了多少。
//
//   node coverage.mjs > coverage.json
//
// “实现”的判定很笨但很硬：某路由在上游 routes.json 里存在，且有人手工写进了
// shadow-cases.json 并标 implemented: true。没有影子用例的路由等于没实现——
// 因为无法证明一致。
import { readFileSync } from 'node:fs';

const routes = JSON.parse(readFileSync('routes.json', 'utf8')).routes;
const shadow = JSON.parse(readFileSync('shadow-cases.json', 'utf8')).cases;

const key = (method, path) => `${method.toUpperCase()} ${path}`;

// 把 express 风格的 `:param` 换成正则，用来把我的用例路径匹配回路由模板。
function toPattern(path) {
  const escaped = path
    .split('/')
    .map((segment) =>
      segment.startsWith(':') ? '[^/]+' : segment.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'),
    )
    .join('/');
  return new RegExp(`^${escaped}$`);
}

const patterns = routes.map((route) => ({
  route,
  regex: toPattern(route.path),
}));

const coveredRoutes = new Map();
for (const testCase of shadow) {
  if (testCase.implemented !== true) continue;
  const path = testCase.path.split('?')[0];
  for (const { route, regex } of patterns) {
    if (route.method !== testCase.method.toUpperCase()) continue;
    if (!regex.test(path)) continue;
    coveredRoutes.set(key(route.method, route.path), route);
  }
}

const total = routes.length;
const covered = coveredRoutes.size;
const byDomain = new Map();
for (const route of routes) {
  const segments = route.path.split('/').filter(Boolean);
  const domain = `/${segments[0] ?? ''}/${segments[1] ?? ''}`;
  const entry = byDomain.get(domain) ?? { total: 0, covered: 0 };
  entry.total += 1;
  if (coveredRoutes.has(key(route.method, route.path))) entry.covered += 1;
  byDomain.set(domain, entry);
}

const domains = [...byDomain.entries()]
  .map(([domain, entry]) => ({ domain, ...entry }))
  .sort((left, right) => right.total - left.total);

process.stdout.write(
  `${JSON.stringify(
    {
      total,
      covered,
      rate: total === 0 ? 0 : Number((covered / total).toFixed(4)),
      coveredRoutes: [...coveredRoutes.keys()].sort(),
      domains,
    },
    null,
    2,
  )}\n`,
);
