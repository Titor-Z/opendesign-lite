// G1 门检查：dist/index.html 引用的资源是否都存在，体积是否超标。
//
//   node parity/check-dist.mjs
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const DIST = 'web-vite/dist';

if (!existsSync(join(DIST, 'index.html'))) {
  console.error('缺少 dist/index.html，先跑 vite build');
  process.exit(1);
}

const html = readFileSync(join(DIST, 'index.html'), 'utf8');
const refs = [...html.matchAll(/(?:src|href)="([^"]+)"/g)]
  .map((match) => match[1])
  .filter((ref) => ref.startsWith('/'));

let missing = 0;
for (const ref of refs) {
  const exists = existsSync(join(DIST, ref));
  if (!exists) missing += 1;
  process.stdout.write(`${exists ? 'OK  ' : '缺  '} ${ref}\n`);
}

let bytes = 0;
let files = 0;
const big = [];
function walk(dir) {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const stat = statSync(full);
    if (stat.isDirectory()) walk(full);
    else {
      bytes += stat.size;
      files += 1;
      if (stat.size > 2 * 1024 * 1024) big.push([stat.size, full]);
    }
  }
}
walk(DIST);
big.sort((left, right) => right[0] - left[0]);

process.stdout.write(`\n产物：${files} 文件，${(bytes / 1048576).toFixed(1)} MB\n`);
process.stdout.write(`超过 2MB 的 chunk：${big.length} 个\n`);
for (const [size, file] of big.slice(0, 8)) {
  process.stdout.write(`  ${(size / 1048576).toFixed(2)} MB  ${file}\n`);
}
process.stdout.write(
  `\nindex.html 里有 #root 容器：${html.includes('id="root"') ? '是' : '否'}\n`,
);

process.exit(missing === 0 ? 0 : 1);
