// 把上游内置资产搬进 assets-vendor/。
//
//   node parity/sync-assets.mjs [--from D:/open-design] [--dry-run]
//
// 策略：**先搬元数据，跳过重媒体**。理由与数据：
//   design-systems   4015 文件 30.9 MB
//   design-templates  742 文件 36.8 MB
// 这些体积里绝大部分是预览图/视频；列表接口读的是 manifest/DESIGN.md/tokens。
// 跳过媒体等于把仓库从 ~72 MB 压到几 MB，而 `/preview` 类端点以后单独按需搬。
//
// 跳过规则集中在这里，别散落到各处：``preview`` 目录，以及图片/视频后缀。
import { cpSync, existsSync, mkdirSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback;
};

const FROM = option('from', 'D:/open-design');
const TO = 'assets-vendor';
const DRY = args.includes('--dry-run');

const DIRS = ['design-systems', 'design-templates', 'skills', 'prompt-templates', 'craft'];
const SKIP_DIRS = new Set(['preview', 'previews', 'node_modules', '.git']);
const SKIP_EXT = /\.(png|jpe?g|gif|webp|avif|mp4|webm|mov|pdf|zip|woff2?|ttf)$/i;

let copied = 0;
let skipped = 0;
let bytes = 0;

function walk(src, dest) {
  const entries = readdirSync(src, { withFileTypes: true });
  for (const entry of entries) {
    const from = join(src, entry.name);
    const target = join(dest, entry.name);
    if (entry.isDirectory()) {
      if (SKIP_DIRS.has(entry.name)) {
        skipped += 1;
        continue;
      }
      walk(from, target);
      continue;
    }
    if (SKIP_EXT.test(entry.name)) {
      skipped += 1;
      continue;
    }
    const size = statSync(from).size;
    copied += 1;
    bytes += size;
    if (!DRY) {
      mkdirSync(dest, { recursive: true });
      cpSync(from, target);
    }
  }
}

for (const dir of DIRS) {
  const source = join(FROM, dir);
  if (!existsSync(source)) {
    process.stderr.write(`跳过（上游没有）：${dir}\n`);
    continue;
  }
  walk(source, join(TO, dir));
}

const summary = {
  from: FROM,
  dirs: DIRS,
  copiedFiles: copied,
  skippedEntries: skipped,
  copiedMb: Math.round((bytes / 1048576) * 10) / 10,
  skippedRule: 'preview 目录 + 图片/视频/字体/压缩包',
  dryRun: DRY,
};
process.stdout.write(`${JSON.stringify(summary, null, 2)}\n`);

if (!DRY) {
  writeFileSync(
    join(TO, 'SYNC.md'),
    [
      '# assets-vendor — 上游内置资产的只读副本',
      '',
      `来源：\`${FROM}\``,
      `目录：${DIRS.join('、')}`,
      '',
      '## 为什么跳过媒体',
      '',
      '| 目录 | 上游体积 |',
      '| --- | --- |',
      '| design-systems | 4015 文件 / 30.9 MB |',
      '| design-templates | 742 文件 / 36.8 MB |',
      '',
      '体积几乎全是预览图与视频；而列表接口读的是 `manifest.json` / `DESIGN.md` / `design-tokens.json`。',
      '所以先搬元数据，`/preview` 类端点要用的媒体以后单独按需搬（`parity/sync-assets.mjs` 里放宽 SKIP_EXT 即可）。',
      '',
      '## 红线',
      '',
      '本目录不得手工修改；同步用 `node parity/sync-assets.mjs`。',
      '',
    ].join('\n'),
  );
}
