// 校验「台账 ↔ 源码标记 ↔ 实际差异」三者一致。
//
// 三条规则：
//   1. `parity/diff-vendor.mjs` 报出的每个 `content` 差异，必须在 `docs/LocalModifications.md`
//      有条目（按「位置」列里的路径前缀匹配）；
//   2. 源码里每个 `// od-patch: LM-xxx` 标记，必须在台账有条目；
//   3. 台账里「需标记 = 是」的每条 LM，必须在源码里至少有一处标记。
//
// 用法：node parity/check-local-mods.mjs [--verbose]
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const DOC = 'docs/LocalModifications.md';
/// 扫标记的根：我们可能打补丁的地方。
const MARKER_ROOTS = ['web-vendor', 'crates', 'web-vite'];
/// 扫描时跳过的目录。
const SKIP_DIRS = new Set(['node_modules', 'target', 'dist', '.git']);

/// 读台账表格，解析出 LM 条目。
function readLedger() {
  const text = fs.readFileSync(DOC, 'utf8');
  const entries = [];
  for (const line of text.split('\n')) {
    if (!line.startsWith('| LM-')) continue;
    const cells = line.split('|').map((cell) => cell.trim());
    // 结构：| LM-ID | 层 | 位置 | 改动 | 为什么 | 重放 | 回退 | 需标记 | 关联 |
    const [, id, layer, location, , , , , needsMarker] = cells;
    const paths = [...location.matchAll(/`([^`]+)`/g)].map((match) => match[1]);
    entries.push({
      id,
      layer,
      location,
      paths,
      needsMarker: needsMarker === '是',
    });
  }
  return entries;
}

/// 递归扫源码里的 `od-patch: LM-xxx` 标记。
function scanMarkers() {
  const markers = new Map(); // LM-ID -> 文件集合
  const walk = (root) => {
    for (const entry of fs.readdirSync(root, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        if (SKIP_DIRS.has(entry.name)) continue;
        walk(path.join(root, entry.name));
        continue;
      }
      if (!/\.(ts|tsx|rs|mjs|cjs|js|css)$/.test(entry.name)) continue;
      const full = path.join(root, entry.name);
      const text = fs.readFileSync(full, 'utf8');
      for (const match of text.matchAll(/od-patch:\s*(LM-\d{3})/g)) {
        const id = match[1];
        if (!markers.has(id)) markers.set(id, new Set());
        markers.get(id).add(full.replace(/\\/g, '/'));
      }
    }
  };
  for (const root of MARKER_ROOTS) {
    if (fs.existsSync(root)) walk(root);
  }
  return markers;
}

/// 取 diff-vendor 的 JSON 结果。
function readVendorDiff() {
  const raw = execFileSync('node', ['parity/diff-vendor.mjs', '--json'], { encoding: 'utf8' });
  return JSON.parse(raw).differences;
}

const ledger = readLedger();
const markers = scanMarkers();
const differences = readVendorDiff();
const problems = [];

const ledgerIds = new Set(ledger.map((entry) => entry.id));

// 规则 1：实际差异必须被某个条目的「位置」覆盖。
for (const difference of differences.filter((item) => item.kind === 'content')) {
  const covered = ledger.some((entry) =>
    entry.paths.some((prefix) => difference.file.startsWith(prefix)),
  );
  if (!covered) {
    problems.push(`未登记差异：${difference.file}（在 ${DOC} 里补一条 LM 条目）`);
  }
}

// 规则 2：标记必须有条目。
for (const [id, files] of markers) {
  if (!ledgerIds.has(id)) {
    problems.push(`悬挂标记：${id} 出现在 ${[...files].join(', ')}，但台账没有该条目`);
  }
}

// 规则 3：需标记的条目必须有标记。
for (const entry of ledger) {
  if (!entry.needsMarker) continue;
  if (!markers.has(entry.id)) {
    problems.push(`缺标记：${entry.id}（${entry.location}）要求打 \`// od-patch: ${entry.id}\`，但没有找到`);
  }
}

if (process.argv.includes('--verbose')) {
  console.log(`台账 ${ledger.length} 条，标记 ${markers.size} 组，实际差异 ${differences.filter((d) => d.kind === 'content').length} 个`);
}

if (problems.length > 0) {
  console.error(`本地化台账自检失败（${problems.length} 项）：`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}
console.log(`本地化台账自检通过：${ledger.length} 条台账 / ${markers.size} 组标记 / ${differences.filter((d) => d.kind === 'content').length} 个文件差异，三方一致`);
