// 比对 `web-vendor/**` 与上游同名路径，输出「哪些文件被本地改过」。
//
// 两级比对：
//   1. 逐字节：文件内容完全一致 → 未改动；
//   2. 行尾归一（CRLF → LF）后再比：归一后一致 → 只差换行符（`eol-only`），不算本地化改动。
//
// 用法：
//   node parity/diff-vendor.mjs            # 人类可读清单
//   node parity/diff-vendor.mjs --json     # 机器可读（供 check-local-mods.mjs 使用）
//   node parity/diff-vendor.mjs --upstream D:/open-design
import fs from 'node:fs';
import path from 'node:path';

/// 上游仓库根。
const upstreamRoot = (() => {
  const index = process.argv.indexOf('--upstream');
  return index >= 0 ? process.argv[index + 1] : 'D:/open-design';
})();

/// 本地副本与上游的相对映射：副本根 → 上游根。
///
/// `onlySrc` 为真时只比 `**/src/**`：`packages/` 下我们只 vendored 源码，
/// 上游的 `dist/`、`tests/`、`node_modules/` 本来就不入库。
const PAIRS = [
  { local: 'web-vendor/apps/web/src', upstream: 'apps/web/src', onlySrc: false },
  { local: 'web-vendor/apps/web/public', upstream: 'apps/web/public', onlySrc: false },
  { local: 'web-vendor/packages', upstream: 'packages', onlySrc: true },
];

/// 与同步无关的目录：依赖与构建产物。
const IGNORED_DIRS = new Set(['node_modules', 'dist', '.git', 'tests', '__snapshots__']);

/// 递归列出目录下所有文件（相对路径，统一 `/`）。
function walk(root, base = '') {
  const out = [];
  for (const entry of fs.readdirSync(path.join(root, base), { withFileTypes: true })) {
    const relative = base ? `${base}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      if (IGNORED_DIRS.has(entry.name)) continue;
      out.push(...walk(root, relative));
    } else {
      out.push(relative);
    }
  }
  return out;
}

/// 归一化行尾，用于识别「只差换行符」。
function normalizeEol(text) {
  return text.replace(/\r\n/g, '\n');
}

/// 比对一对目录，返回差异清单。
function comparePair({ local: localRoot, upstream: upstreamRelRoot, onlySrc }) {
  const upstreamDir = path.join(upstreamRoot, upstreamRelRoot);
  if (!fs.existsSync(localRoot) || !fs.existsSync(upstreamDir)) {
    return [];
  }
  const keep = (relative) => !onlySrc || relative.includes('/src/');
  const localFiles = walk(localRoot).filter(keep);
  const upstreamFiles = new Set(walk(upstreamDir).filter(keep));
  const differences = [];

  for (const relative of localFiles) {
    const localPath = path.join(localRoot, relative);
    const upstreamPath = path.join(upstreamDir, relative);
    if (!fs.existsSync(upstreamPath)) {
      differences.push({ file: `${localRoot}/${relative}`, kind: 'local-only', bytesDelta: 0 });
      continue;
    }
    const localText = fs.readFileSync(localPath, 'utf8');
    const upstreamText = fs.readFileSync(upstreamPath, 'utf8');
    if (localText === upstreamText) continue;
    const eolOnly = normalizeEol(localText) === normalizeEol(upstreamText);
    differences.push({
      file: `${localRoot}/${relative}`,
      upstream: `${upstreamRelRoot}/${relative}`,
      kind: eolOnly ? 'eol-only' : 'content',
      bytesDelta: Buffer.byteLength(localText) - Buffer.byteLength(upstreamText),
      linesDelta:
        localText.split('\n').length - upstreamText.split('\n').length,
    });
  }

  for (const relative of upstreamFiles) {
    if (!localFiles.includes(relative)) {
      differences.push({ file: `${localRoot}/${relative}`, kind: 'missing-locally', bytesDelta: 0 });
    }
  }
  return differences;
}

const differences = PAIRS.flatMap((pair) => comparePair(pair));

if (process.argv.includes('--json')) {
  console.log(JSON.stringify({ upstreamRoot, differences }, null, 2));
  process.exit(0);
}

const content = differences.filter((item) => item.kind === 'content');
const eolOnly = differences.filter((item) => item.kind === 'eol-only');
const other = differences.filter((item) => !['content', 'eol-only'].includes(item.kind));

console.log(`上游：${upstreamRoot}`);
console.log(`实质改动 ${content.length} 个，仅换行符 ${eolOnly.length} 个，其它 ${other.length} 个`);
for (const item of content) {
  console.log(`  [content] ${item.file}  (+${item.bytesDelta} bytes, ${item.linesDelta > 0 ? '+' : ''}${item.linesDelta} 行)`);
}
for (const item of eolOnly) {
  console.log(`  [eol-only] ${item.file}  (+${item.bytesDelta} bytes)`);
}
for (const item of other) {
  console.log(`  [${item.kind}] ${item.file}`);
}
