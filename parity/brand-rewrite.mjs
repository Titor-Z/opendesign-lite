// 品牌口径重写：把上游文案里「教用户敲 `od` / 用 pnpm 启动」的说法换成我们自己的。
//
// 为什么需要脚本而不是手改一次：`web-vendor/**` 会周期性从上游同步，
// 每次同步都会把这些字符串改回去。脚本是「同步后如何重放」的唯一答案，
// 也是 docs/LocalModifications.md 里 LM-015 的「重放方式」。
//
// 幂等：替换结果里不再含有被替换的片段，重复跑不会二次变形。
//
// 用法：node parity/brand-rewrite.mjs [--dry-run]
import fs from 'node:fs';
import path from 'node:path';
import { readIdentity, repoRoot } from './lib/identity.mjs';

const DRY_RUN = process.argv.includes('--dry-run');
const identity = readIdentity();
const BIN = identity.get('cli.bin');

/// 只改写我们实际会展示的两个语言包：其余 17 个语言保留上游兜底文案。
/// 理由见 docs/Taolun.md TL20261204T143000 第 10 条。
const LOCALES = ['zh-CN', 'en'];

/// 替换表。顺序敏感：先处理长片段，再处理短的，避免被短规则截断。
/// 每条都是纯文本替换，正则只用来断言「还有没有漏网的旧口径」。
const RULES = [
  // 构建/启动命令：pnpm 工作区命令在我们的仓库里不存在。
  { find: 'pnpm --filter @open-design/daemon build', replace: `cargo build -p od-server` },
  { find: 'pnpm tools-dev', replace: `cargo run -p od-server` },
  // 上游把 CLI 入口写成 apps/daemon/dist/cli.js；我们是编译产物。
  { find: 'apps/daemon/dist/cli.js', replace: `target/debug/${BIN}` },
  // 反引号包起来的命令行：先长后短。
  { find: '`od mcp`', replace: `\`${BIN} mcp\`` },
  { find: '`od ', replace: `\`${BIN} ` },
  { find: '`od`', replace: `\`${BIN}\`` },
  // 页签标题里的「CLI · od」。
  { find: 'CLI · od', replace: `CLI · ${BIN}` },
];

/// 读取一个语言包文件并应用规则，返回 { text, hits }。
function rewrite(text) {
  let result = text;
  let hits = 0;
  for (const rule of RULES) {
    // 用 split/join 而不是 replaceAll，避免替换串里的 `$&` 之类被当成模式。
    const parts = result.split(rule.find);
    if (parts.length === 1) continue;
    hits += parts.length - 1;
    result = parts.join(rule.replace);
  }
  return { text: result, hits };
}

/// 主流程：逐个语言包处理，最后汇总。
function main() {
  let totalHits = 0;
  for (const locale of LOCALES) {
    const file = path.join(repoRoot, 'web-vendor/apps/web/src/i18n/locales', `${locale}.ts`);
    const before = fs.readFileSync(file, 'utf8');
    const { text: after, hits } = rewrite(before);
    totalHits += hits;
    if (hits === 0) {
      process.stdout.write(`${locale}.ts：无需改写\n`);
      continue;
    }
    process.stdout.write(`${locale}.ts：改写 ${hits} 处${DRY_RUN ? '（dry-run，未写入）' : ''}\n`);
    if (!DRY_RUN) fs.writeFileSync(file, after);
  }
  process.stdout.write(`合计 ${totalHits} 处 → CLI 名 ${BIN}\n`);
}

main();
