// 扫出 web-vendor 里引用的第三方包（用于生成 web-vite 的依赖清单）。
//
//   node parity/vendor-deps.mjs > vendor-deps.json
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const ROOTS = [
  'web-vendor/web/src',
  'web-vendor/packages/contracts/src',
  'web-vendor/packages/components/src',
  'web-vendor/packages/host/src',
  'web-vendor/packages/diagnostics/src',
];

function walk(dir, acc = []) {
  if (!dir) return acc;
  let entries = [];
  try {
    entries = readdirSync(dir);
  } catch {
    return acc;
  }
  for (const name of entries) {
    const full = join(dir, name);
    const stat = statSync(full);
    if (stat.isDirectory()) walk(full, acc);
    else if (/\.(ts|tsx)$/.test(name)) acc.push(full);
  }
  return acc;
}

const pattern = /from\s+['"]([^'"]+)['"]|import\s+['"]([^'"]+)['"]/g;
const counts = new Map();
for (const root of ROOTS) {
  for (const file of walk(root)) {
    const text = readFileSync(file, 'utf8');
    for (const match of text.matchAll(pattern)) {
      const spec = match[1] ?? match[2];
      if (!spec) continue;
      if (spec.startsWith('.') || spec.startsWith('@open-design/') || spec.startsWith('@/')) continue;
      if (spec.startsWith('node:')) continue;
      const name = spec.startsWith('@') ? spec.split('/').slice(0, 2).join('/') : spec.split('/')[0];
      counts.set(name, (counts.get(name) ?? 0) + 1);
    }
  }
}

const sorted = [...counts.entries()].sort((left, right) => right[1] - left[1]);
process.stdout.write(`${JSON.stringify(Object.fromEntries(sorted), null, 2)}\n`);
