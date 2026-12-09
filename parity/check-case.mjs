// 大小写敏感审计（Linux 独有失败面）。
//
// 为什么需要它：Windows 与 macOS 的默认文件系统**大小写不敏感**，所以
// `SKILL.md` 被写成 `skill.md`、或者两个只差大小写的文件同时存在，本地永远看不出来；
// 打包成 Linux 版之后就是「文件找不到 / 列表少一项 / 页面白屏」。
//
// 做法（不依赖文件系统的大小写行为）：
//   1. 逐级 `readdir` 拿真实条目名，按**字节精确**比对每个路径段；
//   2. 收集「仅大小写不同」的重复路径，这类路径在 Windows/macOS 上会互相覆盖。
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { ASSET_TREES } from './lib/assets-manifest.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/// 递归收集相对 key（与清单同一形态：`tree/.../file`，正斜杠）。
function collectKeys(tree) {
  const keys = [];
  const walk = (absolute, relative) => {
    let entries;
    try {
      entries = fs.readdirSync(absolute, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const key = relative ? `${relative}/${entry.name}` : entry.name;
      const child = path.join(absolute, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) {
        walk(child, key);
        continue;
      }
      if (entry.isFile()) keys.push(key);
    }
  };
  walk(path.join(ROOT, tree), tree);
  return keys;
}

/// 逐段精确解析：每段都必须在上一级目录的 `readdir` 结果里**原样**出现。
function resolveExact(key) {
  const segments = key.split('/');
  let absolute = ROOT;
  for (let index = 0; index < segments.length; index += 1) {
    const segment = segments[index];
    let names;
    try {
      names = fs.readdirSync(absolute);
    } catch {
      names = [];
    }
    if (names.includes(segment)) {
      absolute = path.join(absolute, segment);
      continue;
    }
    // 找不到就给出「仅大小写不同」的候选，便于直接改回正确写法。
    const near = names.filter((name) => name.toLowerCase() === segment.toLowerCase());
    return { ok: false, at: segments.slice(0, index + 1).join('/'), near };
  }
  return { ok: true };
}

const problems = [];
/** @type {Map<string, string[]>} */
const folded = new Map();

for (const tree of ASSET_TREES) {
  const keys = collectKeys(tree);
  if (keys.length === 0) {
    problems.push(`资产树为空或不存在：${tree}`);
    continue;
  }
  for (const key of keys) {
    const resolved = resolveExact(key);
    if (!resolved.ok) {
      const hint = resolved.near.length > 0 ? `（磁盘上是 ${resolved.near.join(' / ')}）` : '';
      problems.push(`无法按原样解析：${key} 断在 ${resolved.at} ${hint}`.trim());
    }
    const bucket = folded.get(key.toLowerCase()) ?? [];
    bucket.push(key);
    folded.set(key.toLowerCase(), bucket);
  }
  console.log(`[case] 已检查 ${tree}：${keys.length} 个文件`);
}

// 仅大小写不同的路径：Linux 上并存，Windows/macOS 上互相覆盖 → 必须消除。
for (const [lower, bucket] of folded) {
  if (bucket.length > 1) {
    problems.push(`仅大小写不同的重复路径（在 Windows/macOS 上会互相覆盖）：${bucket.join(' | ')}`);
  }
  void lower;
}

if (problems.length > 0) {
  console.error(`[case] 发现 ${problems.length} 个大小写问题：`);
  for (const problem of problems.slice(0, 50)) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log('[case] 通过：所有资产路径在大小写敏感的文件系统上同样可解析');
