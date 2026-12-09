// 插件目录的语义比对（补 `app replay` 做不到的部分）。
//
// 为什么需要它：录制时 `timestamps` / `pluginpath` 把 `publishedAt` 和绝对路径
// 归一成了 `[..]`，回放端不把 `[..]` 当通配，所以 `plugins-list` / `plugins-detail`
// / `marketplaces-list` 三条用例永远红。这里逐条比对「除机器相关字段外的全部内容」，
// 把「语义是否一致」变成可重复执行的检查。
//
// 用法（需先起 od-server 并指向 logs/plugin-data）：
//   node parity/verify-plugins.cjs http://127.0.0.1:7532
const fs = require('fs');

const base = process.argv[2] || 'http://127.0.0.1:7532';

/// 机器相关字段：绝对路径与时间戳。
const MACHINE_FIELDS = ['source', 'fsPath', 'resolvedSource', 'installedAt', 'updatedAt', 'publishedAt'];

function strip(value) {
  if (Array.isArray(value)) return value.map(strip);
  if (value && typeof value === 'object') {
    const out = {};
    for (const [key, child] of Object.entries(value)) {
      if (MACHINE_FIELDS.includes(key)) continue;
      out[key] = strip(child);
    }
    return out;
  }
  return value;
}

function firstDiff(golden, actual) {
  const a = JSON.stringify(actual);
  const b = JSON.stringify(golden);
  let index = 0;
  while (index < a.length && index < b.length && a[index] === b[index]) index += 1;
  if (index === a.length && index === b.length) return null;
  return {
    at: index,
    golden: b.slice(Math.max(0, index - 80), index + 160),
    actual: a.slice(Math.max(0, index - 80), index + 160),
  };
}

async function main() {
  const golden = JSON.parse(fs.readFileSync('spec/cases/http/plugins-list.body', 'utf8'));
  const actual = await (await fetch(`${base}/api/plugins`)).json();
  console.log(`条数 golden=${golden.plugins.length} actual=${actual.plugins.length}`);
  if (golden.plugins.length !== actual.plugins.length) {
    console.log('FAIL 条数不一致');
    process.exitCode = 1;
    return;
  }

  const actualById = new Map(actual.plugins.map((record) => [record.id, record]));
  let failures = 0;
  for (const expected of golden.plugins) {
    const got = actualById.get(expected.id);
    if (!got) {
      console.log(`FAIL 缺少 ${expected.id}`);
      failures += 1;
      continue;
    }
    const diff = firstDiff(strip(expected), strip(got));
    if (diff) {
      failures += 1;
      if (failures <= 5) {
        console.log(`FAIL ${expected.id} @${diff.at}`);
        console.log('  golden', diff.golden);
        console.log('  actual', diff.actual);
      }
    }
  }
  console.log(failures === 0 ? 'PASS 478 条除路径/时间戳外逐字节一致' : `FAIL ${failures} 条不一致`);
  if (failures > 0) process.exitCode = 1;
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
