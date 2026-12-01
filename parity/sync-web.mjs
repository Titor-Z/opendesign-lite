// 从上游把前端源代码同步进 web-vendor/（幂等）。
//
//   node parity/sync-web.mjs --from D:/open-design --dry-run
//   node parity/sync-web.mjs --from D:/open-design
//
// 只复制下面这张表里的目录，其余一概不动；每条映射都是「上游目录 → 本仓库目录」。
// `--dry-run` 只打印差异，不写盘。
import { cpSync, existsSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const MAP = [
  ['apps/web/src', 'web-vendor/apps/web/src'],
  ['apps/web/public', 'web-vendor/apps/web/public'],
  ['packages/contracts/src', 'web-vendor/packages/contracts/src'],
  ['packages/components/src', 'web-vendor/packages/components/src'],
  ['packages/host/src', 'web-vendor/packages/host/src'],
  ['packages/diagnostics/src', 'web-vendor/packages/diagnostics/src'],
  ['LICENSE', 'web-vendor/LICENSE'],
];

const args = process.argv.slice(2);
const fromIndex = args.indexOf('--from');
const upstream = fromIndex >= 0 ? args[fromIndex + 1] : null;
const dryRun = args.includes('--dry-run');

if (!upstream) {
  process.stderr.write('用法：node parity/sync-web.mjs --from <上游仓库根> [--dry-run]\n');
  process.exit(2);
}

function walk(root, acc = []) {
  if (!existsSync(root)) return acc;
  const stat = statSync(root);
  if (!stat.isDirectory()) {
    acc.push(root);
    return acc;
  }
  for (const name of readdirSync(root)) {
    if (name === 'node_modules' || name === '.next' || name === 'dist') continue;
    walk(join(root, name), acc);
  }
  return acc;
}

function listRelative(root) {
  return new Set(walk(root).map((file) => relative(root, file).replaceAll('\\', '/')));
}

/** 读上游与本地同一条映射，统计三类差异。 */
function diff(upstreamDir, localDir) {
  const upstreamFiles = listRelative(upstreamDir);
  const localFiles = listRelative(localDir);
  const added = [...upstreamFiles].filter((file) => !localFiles.has(file));
  const removed = [...localFiles].filter((file) => !upstreamFiles.has(file));
  const changed = [...upstreamFiles].filter((file) => {
    if (!localFiles.has(file)) return false;
    const left = readFileSync(join(upstreamDir, file));
    const right = readFileSync(join(localDir, file));
    return left.length !== right.length || !left.equals(right);
  });
  return { total: upstreamFiles.size, added, removed, changed };
}

let grand = { added: 0, removed: 0, changed: 0, total: 0 };

for (const [upstreamPath, localPath] of MAP) {
  const source = join(upstream, upstreamPath);
  const target = join('.', localPath);
  if (!existsSync(source)) {
    process.stderr.write(`跳过（上游不存在）：${upstreamPath}\n`);
    continue;
  }
  const result = diff(source, target);
  grand = {
    total: grand.total + result.total,
    added: grand.added + result.added.length,
    removed: grand.removed + result.removed.length,
    changed: grand.changed + result.changed.length,
  };
  process.stdout.write(
    `${upstreamPath} → ${localPath}: 共 ${result.total}，新增 ${result.added.length}，变更 ${result.changed.length}，多余 ${result.removed.length}\n`,
  );
  if (dryRun) {
    for (const file of result.added.slice(0, 5)) process.stdout.write(`  + ${file}\n`);
    for (const file of result.changed.slice(0, 5)) process.stdout.write(`  ~ ${file}\n`);
    for (const file of result.removed.slice(0, 5)) process.stdout.write(`  - ${file}\n`);
    continue;
  }
  rmSync(target, { recursive: true, force: true });
  cpSync(source, target, { recursive: true });
}

process.stdout.write(
  `\n合计：${grand.total} 个文件，新增 ${grand.added}，变更 ${grand.changed}，删除 ${grand.removed}${dryRun ? '（未写盘）' : ''}\n`,
);

if (!dryRun) {
  // 把上游 commit 写回 SYNC.md 顶部表格，方便回溯。
  const headerPath = 'web-vendor/SYNC.md';
  if (existsSync(headerPath)) {
    const text = readFileSync(headerPath, 'utf8');
    let commit = 'unknown';
    try {
      commit = readFileSync(join(upstream, '.git/HEAD'), 'utf8').trim();
    } catch {
      // 上游若不是 git 仓库，保持 unknown。
    }
    const patched = text.replace(/\| commit \| `[^`]*` \|/, `| commit | \`${commit}\` |`);
    writeFileSync(headerPath, patched);
  }
}
