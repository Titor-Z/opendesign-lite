// 资产清单的单一实现：构建与校验共用一个函数，避免「两份遍历逻辑各自漂移」。
//
// 为什么需要清单：安装包把 163 MB 资产装进只读目录，一旦某个文件被误删或被杀软
// 隔离，前端只会白屏或回空列表。清单让「安装不完整」变成一条可读的结论。
//
// 跨平台约束（这是本文件最容易被改错的地方）：
//   1. key 一律用 `/` 分隔 —— Windows 的 `path.join` 会产出 `\`，直接落盘会让三平台
//      的清单逐字节不同，CI 就无法用「三平台一致」做判据。
//   2. 只降 hash 取前 16 位：完整 sha256 没有必要，前缀足以发现损坏且文件更小。
//   3. 排序固定：按 key 的字节序排序，保证同一棵树在任何机器上生成同一份文件。
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

/// 参与清单位的两棵资产树（相对仓库根）。
export const ASSET_TREES = ['assets-vendor', 'web-vite/dist'];

/// 清单文件名（仓库根）。
export const MANIFEST_FILE = 'assets-manifest.json';

/// 把绝对路径转成清单 key：统一正斜杠、相对仓库根。
export function toManifestKey(root, absolutePath) {
  return path.relative(root, absolutePath).split(path.sep).join('/');
}

/// 递归收集文件（跳过符号链接，避免把 junction 指到的 node_modules 拉进来）。
function collectFiles(start) {
  /** @type {string[]} */
  const out = [];
  const walk = (directory) => {
    const entries = fs.readdirSync(directory, { withFileTypes: true });
    for (const entry of entries) {
      const absolute = path.join(directory, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) {
        walk(absolute);
        continue;
      }
      if (entry.isFile()) out.push(absolute);
    }
  };
  if (fs.existsSync(start)) walk(start);
  return out;
}

/// 单个文件的「大小 + 内容前缀哈希」。
function digestFile(absolutePath) {
  const bytes = fs.readFileSync(absolutePath);
  const hash = crypto.createHash('sha256').update(bytes).digest('hex').slice(0, 16);
  return { bytes: bytes.length, hash };
}

/// 构建清单对象（不落盘）：`{ version, trees, files, totals }`。
export function buildManifest(root, version) {
  /** @type {Record<string, { bytes: number, hash: string }>} */
  const files = {};
  /** @type {Record<string, { files: number, bytes: number }>} */
  const trees = {};
  for (const tree of ASSET_TREES) {
    const start = path.join(root, tree);
    let fileCount = 0;
    let totalBytes = 0;
    for (const absolute of collectFiles(start)) {
      const key = toManifestKey(root, absolute);
      const digest = digestFile(absolute);
      files[key] = digest;
      fileCount += 1;
      totalBytes += digest.bytes;
    }
    trees[tree] = { files: fileCount, bytes: totalBytes };
  }
  // 固定排序：保证不同机器上生成的文件逐字节一致。
  const sortedKeys = Object.keys(files).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  /** @type {Record<string, { bytes: number, hash: string }>} */
  const ordered = {};
  for (const key of sortedKeys) ordered[key] = files[key];
  return {
    // 与安装包版本绑定：升级后清单跟着换，能识别「新壳配旧资源」。
    version,
    // 只记录树级汇总，明细在 files 里。
    trees,
    totals: {
      files: sortedKeys.length,
      bytes: sortedKeys.reduce((sum, key) => sum + ordered[key].bytes, 0),
    },
    files: ordered,
  };
}

/// 序列化成稳定的 JSON 文本（2 空格缩进 + 结尾换行）。
export function serializeManifest(manifest) {
  return `${JSON.stringify(manifest, null, 2)}\n`;
}

/// 读回已落盘的清单；缺失或损坏返回 `null`。
export function readManifest(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {
    return null;
  }
}
