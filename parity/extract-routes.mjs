// 从上游 daemon 源码抽取 HTTP 路由清单。
//
//   node extract-routes.mjs > routes.json
//
// 只做静态扫描。三种注册形态都要收，否则清单会静默缺项：
//   1. 字符串路径：`app.get('/api/...', …)`、`router.post('/api/...', …)`
//   2. 正则字面量：`app.get(/^\/api\/projects\/([^/]+)\/files\/(.+)\/versions$/u, …)`
//      —— 含多段路径参数的路由都走这条，早期只扫字符串时 `files/:name/versions*`
//      与 `comment-sync-state` 整批丢失。
//   3. 方法循环：`for (const m of ['get','post']) app[m]('/api/…')` —— 静态扫描
//      无法确定实际方法，记 `ANY` 并标 `registeredBy: 'method-loop'`。
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';

const ROOT = 'D:/open-design/apps/daemon/src';
const METHODS = ['get', 'post', 'put', 'patch', 'delete'];

/** 递归收集 .ts 文件。 */
function walk(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...walk(full));
    else if (name.endsWith('.ts')) out.push(full);
  }
  return out;
}

/** 统计某索引处的行号（1 起始）。 */
function lineAt(text, index) {
  return text.slice(0, index).split('\n').length;
}

/**
 * 把正则字面量的源码转成 express 风格路径。
 * `\/` → `/`，`([^/]+)` → `:param`，`(.+)` / `(.*)` → `*splat`，其余分组括号去掉。
 */
function regexSourceToPath(source) {
  let path = source.replace(/^\\?\^/, '');
  path = path.split('\\/').join('/');
  path = path.split('([^/]+)').join(':param');
  path = path.split('([^/]*)').join(':param');
  path = path.split('(.+)').join('*splat');
  path = path.split('(.*)').join('*splat');
  path = path.split('(').join('');
  path = path.split(')').join('');
  path = path.split('$').join('');
  path = path.split('?').join('');
  if (!path.startsWith('/')) path = `/${path}`;
  // 项目路由的第一段恒为项目 id，命名成 `:id` 比 `:param` 可读。
  return path.replace('/api/projects/:param', '/api/projects/:id');
}

/**
 * 扫描 `.get(/…/u,` 这种正则字面量注册。
 *
 * 逐字符找未转义的 `/` 作为收尾，避免用正则去描述正则而写错。
 */
function scanRegexRegistrations(text, onFound) {
  const methodPattern = new RegExp(`\\.(${METHODS.join('|')})\\(\\s*`, 'g');
  for (const match of text.matchAll(methodPattern)) {
    const start = match.index + match[0].length;
    if (text[start] !== '/') continue;
    let index = start + 1;
    let escaped = false;
    let inClass = false;
    while (index < text.length) {
      const char = text[index];
      if (escaped) {
        escaped = false;
      } else if (char === '\\') {
        escaped = true;
      } else if (inClass) {
        // 字符类内的 `/`（如 `[^/]`）不是正则的收尾符。
        if (char === ']') inClass = false;
      } else if (char === '[') {
        inClass = true;
      } else if (char === '/') {
        break;
      } else if (char === '\n') {
        break;
      }
      index += 1;
    }
    if (text[index] !== '/') continue;
    const source = text.slice(start + 1, index);
    if (!source.includes('api')) continue;
    onFound({
      method: match[1].toUpperCase(),
      path: regexSourceToPath(source),
      line: lineAt(text, match.index),
      registeredBy: 'regex',
      regexSource: `/${source}/`,
    });
  }
}

/** 扫描字符串路径注册（原逻辑）。 */
function scanStringRegistrations(text, onFound) {
  const pattern = new RegExp(
    `\\.(${METHODS.join('|')})\\(\\s*['"\`](\\/[^'"\`]*)['"\`]`,
    'g',
  );
  for (const match of text.matchAll(pattern)) {
    onFound({
      method: match[1].toUpperCase(),
      path: match[2],
      line: lineAt(text, match.index),
    });
  }
}

/** 扫描方法循环注册 `app[m]('/api/…')`。 */
function scanMethodLoopRegistrations(text, onFound) {
  const pattern = /app\[(?:method|m)\]\(\s*['"`](\/[^'"`]*)['"`]/g;
  for (const match of text.matchAll(pattern)) {
    if (!match[1].startsWith('/api/')) continue;
    onFound({
      method: 'ANY',
      path: match[1],
      line: lineAt(text, match.index),
      registeredBy: 'method-loop',
    });
  }
}

const routes = [];
for (const file of walk(ROOT)) {
  const text = readFileSync(file, 'utf8');
  const filePath = relative(ROOT, file).replaceAll('\\', '/');
  const push = (route) => routes.push({ ...route, file: filePath });
  scanStringRegistrations(text, push);
  scanRegexRegistrations(text, push);
  scanMethodLoopRegistrations(text, push);
}

// 去重：同一 (method, path) 多处注册时只留一条，并记下注册形态。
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

const byMethod = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'ANY'].map((method) => ({
  method,
  count: unique.filter((route) => route.method === method).length,
}));

process.stdout.write(
  `${JSON.stringify(
    {
      generatedFrom: ROOT,
      rawRegistrations: routes.length,
      uniqueRoutes: unique.length,
      byMethod,
      routes: unique,
    },
    null,
    2,
  )}\n`,
);
