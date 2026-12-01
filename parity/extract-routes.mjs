// 从上游 daemon 源码抽取 HTTP 路由清单。
//
//   node extract-routes.mjs > routes.json
//
// 只做静态扫描：找 `.get('/api/...')` 这类注册语句。上游用 express 风格的
// `app.get(path, handler)`，也有 `router.post(path, ...)`，因此按方法名匹配。
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const ROOT = 'D:/open-design/apps/daemon/src';
const METHODS = ['get', 'post', 'put', 'patch', 'delete'];

function walk(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...walk(full));
    else if (name.endsWith('.ts')) out.push(full);
  }
  return out;
}

const pattern = new RegExp(
  `\\.(${METHODS.join('|')})\\(\\s*['"\`](\\/[^'"\`]*)['"\`]`,
  'g',
);

const routes = [];
for (const file of walk(ROOT)) {
  const text = readFileSync(file, 'utf8');
  for (const match of text.matchAll(pattern)) {
    const method = match[1].toUpperCase();
    const path = match[2];
    const line = text.slice(0, match.index).split('\n').length;
    routes.push({ method, path, file: relative(ROOT, file).replaceAll('\\', '/'), line });
  }
}

// 去重：同一 (method, path) 在多处注册时只留一条，但记下所有位置。
const byKey = new Map();
for (const route of routes) {
  const key = `${route.method} ${route.path}`;
  const existing = byKey.get(key);
  if (existing === undefined) byKey.set(key, { ...route, sites: 1 });
  else existing.sites += 1;
}

const unique = [...byKey.values()].sort((left, right) =>
  `${left.path} ${left.method}`.localeCompare(`${right.path} ${right.method}`),
);

process.stdout.write(
  `${JSON.stringify(
    {
      generatedFrom: ROOT,
      rawRegistrations: routes.length,
      uniqueRoutes: unique.length,
      byMethod: METHODS.map((method) => ({
        method: method.toUpperCase(),
        count: unique.filter((route) => route.method === method.toUpperCase()).length,
      })),
      routes: unique,
    },
    null,
    2,
  )}\n`,
);
