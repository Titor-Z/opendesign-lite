// 生成 `assets-manifest.json`（安装包资源完整性的判据）。
//
// 用法：
//   node parity/build-assets-manifest.mjs            # 仓库根写 assets-manifest.json
//   node parity/build-assets-manifest.mjs --check    # 与已落盘的清单比对，不一致即失败
//
// 为什么把两种模式放一个脚本：CI 里「生成」与「校验」必须是同一份实现，
// 拆成两个文件迟早会出现「校验脚本自己遍历错了但仍然报绿」。
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { IdentityConfig } from './lib/identity.mjs';
import {
  MANIFEST_FILE,
  buildManifest,
  readManifest,
  serializeManifest,
} from './lib/assets-manifest.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const CHECK = process.argv.includes('--check');
const manifestPath = path.join(ROOT, MANIFEST_FILE);
const identity = new IdentityConfig(ROOT);
const version = identity.get('product.version');

const current = buildManifest(ROOT, version);
const text = serializeManifest(current);

if (!CHECK) {
  fs.writeFileSync(manifestPath, text, 'utf8');
  console.log(
    `[assets] 已写入 ${MANIFEST_FILE}：${current.totals.files} 个文件 / ` +
      `${(current.totals.bytes / 1024 / 1024).toFixed(1)} MB（版本 ${version}）`,
  );
  for (const [tree, stat] of Object.entries(current.trees)) {
    console.log(`[assets]   ${tree}: ${stat.files} 个文件 / ${(stat.bytes / 1024 / 1024).toFixed(1)} MB`);
  }
  process.exit(0);
}

const recorded = readManifest(manifestPath);
if (!recorded) {
  console.error(`[assets] 缺少或无法解析 ${MANIFEST_FILE}；先跑 node parity/build-assets-manifest.mjs`);
  process.exit(1);
}

// 三类差异分开报：版本不对、文件少了、文件内容变了。混在一起只说「不一致」没法排查。
const problems = [];
if (recorded.version !== current.version) {
  problems.push(`版本不符：清单 ${recorded.version} / 当前 ${current.version}`);
}
const recordedKeys = Object.keys(recorded.files ?? {});
const currentKeys = Object.keys(current.files);
const missing = recordedKeys.filter((key) => !(key in current.files));
const extra = currentKeys.filter((key) => !(key in (recorded.files ?? {})));
const changed = currentKeys.filter(
  (key) => key in (recorded.files ?? {}) && recorded.files[key].hash !== current.files[key].hash,
);
for (const key of missing.slice(0, 20)) problems.push(`缺失：${key}`);
for (const key of extra.slice(0, 20)) problems.push(`新增未登记：${key}`);
for (const key of changed.slice(0, 20)) problems.push(`内容变化：${key}`);

if (missing.length + extra.length + changed.length > 20) {
  problems.push(`（其余 ${missing.length + extra.length + changed.length - 20} 条差异已省略）`);
}

if (problems.length > 0) {
  console.error(`[assets] 清单与磁盘不一致（共 ${problems.length} 条）：`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log(`[assets] 清单校验通过：${current.totals.files} 个文件与 ${MANIFEST_FILE} 一致`);
