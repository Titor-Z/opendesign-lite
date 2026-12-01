// 回放守卫：只允许"已知的预期差异"，出现新差异就红。
//
//   node parity/replay-guard.mjs
//
// 为什么需要它：`app replay` 没有 app 级的 known-diffs 机制，那几条预期差异会一直
// 出现在报告里。没有守卫时，"多了几条差异"就淹没在噪声里；有了守卫，差异集合一变
// 就会失败，逼人回来看。
import { execFileSync } from 'node:child_process';

const REPO = 'D:/opendesign-lite';
const BUILD =
  'D:/opendesign-lite/target/release/od-server.exe --port 7461 --data D:/opendesign-lite/tmp-replay-guard';

// 已知且**有理由**的差异：从 `rust/REPLAY.md` 抄来。
// 键是 `用例名|JSON 路径|差异种类`，值是保留理由。
const EXPECTED = new Map([
  ['app-config|$.config.telemetry|missing key', '本地版不收集遥测'],
  ['health|$.version|value', '版本号本来不同'],
  ['version|$.version.version|value', '版本号本来不同'],
  ['mcp-servers|$.templates|missing key', '上游内置 MCP 模板目录未搬运'],
  ['design-systems|$.designSystems[50].swatches[1]|value', '51 套里仅 1 套的 support 槽取色与上游不同（回退优先级待核）'],
  ['prompt-templates|$.promptTemplates[69].id|value', '同一 surface 内的排序与上游有 1 处差异（内容一致，仅顺序）'],
  ['agents|$.agents[0].id|value', '上游列 27 个 CLI；我们只支持 pi / opencode（范围决定，见 SURFACE）'],
  ['design-templates|$.designTemplates[20].examplePrompt|value', 'derivePrompt 的取值与上游有 1 处差异（第 20 条），待核'],
  ['skills|$.skills[67].triggers[3]|type', '源文件里有一条畸形 trigger（`1 figma` 那行），两边的 YAML 解析器给出了不同形状；只此一条'],
  ['design-templates|$.designTemplates[0].id|value', '条数已对齐（126，含 11 个派生条目）；仅整体顺序不同——上游不是按目录名字典序'],
  ['skills|$.skills[0].id|value', '技能根目录不同'],
]);

let report;
try {
  report = JSON.parse(
    execFileSync('rust-anything', ['app', 'replay', REPO, '--build', BUILD, '--json'], {
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
    }),
  );
} catch (error) {
  try {
    report = JSON.parse(error.stdout ?? '');
  } catch {
    process.stderr.write(`无法解析 replay 输出：${String(error.stdout).slice(0, 400)}\n`);
    process.exit(2);
  }
}

const failures = report.failures ?? [];
const unexpected = [];
const seen = new Set();

for (const failure of failures) {
  const name = failure.case ?? '(未命名)';
  for (const problem of failure.problems ?? []) {
    const path = problem.at?.path ?? '(无路径)';
    const kind = problem.at?.kind ?? problem.field ?? '(无种类)';
    const key = `${name}|${path}|${kind}`;
    if (EXPECTED.has(key)) {
      seen.add(key);
      continue;
    }
    unexpected.push(`${key} — ${String(problem.detail ?? '').split('\n')[0].slice(0, 120)}`);
  }
}

const missing = [...EXPECTED.keys()].filter((key) => !seen.has(key));

process.stdout.write(`回放：${report.passed}/${report.total} 通过，失败 ${failures.length}\n`);
process.stdout.write(`预期差异命中 ${seen.size}/${EXPECTED.size}\n`);

if (unexpected.length > 0) {
  process.stdout.write(`\n出现未预期的差异（${unexpected.length} 条）：\n`);
  for (const line of unexpected.slice(0, 20)) process.stdout.write(`  ${line}\n`);
}
if (missing.length > 0) {
  process.stdout.write(`\n以下预期差异不再出现（可能已修好，请更新守卫名单）：\n`);
  for (const key of missing) process.stdout.write(`  ${key}（${EXPECTED.get(key)}）\n`);
}

process.exitCode = unexpected.length === 0 && missing.length === 0 ? 0 : 1;
