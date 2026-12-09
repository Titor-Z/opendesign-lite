// 回放守卫：只允许"已知的预期差异"，出现新差异就红。
//
//   node parity/replay-guard.mjs
//
// 为什么需要它：`app replay` 没有 app 级的 known-diffs 机制，那几条预期差异会一直
// 出现在报告里。没有守卫时，"多了几条差异"就淹没在噪声里；有了守卫，差异集合一变
// 就会失败，逼人回来看。
import { execFileSync } from 'node:child_process';
import { binaryPath } from './lib/identity.mjs';

const REPO = 'D:/opendesign-lite';
const BUILD = `${binaryPath('release', REPO)} --port 7461 --data ${REPO}/tmp-replay-guard`;

// 已知且**有理由**的差异：从 `rust/REPLAY.md` 抄来。
// 键是 `用例名|JSON 路径|差异种类`，值是保留理由。
// 当前录制集只有 delete-project-missing；以下旧名单对应已移出录制集的用例，
// 保留条目会一直误报「不再出现」——重新录制那些端点时按需加回。
const EXPECTED = new Map([
  // share-state：上游先验工作区身份（无身份 409），我们单机版无工作区、无发布记录，
  // 按 SURFACE 规则一回答「事实」：项目存在→200 空形状，项目不存在→404。
  // 案例里用的 p1 在录制库里不存在，所以三个差异都源于「先验存在性」这一个决定。
  ['share-state-unbound|(无路径)|409→404', '单机版无工作区身份：share-state 先查项目存在性（不存在 404），上游先验身份（409）'],
  ['share-state-unbound|(无路径)|missing key', '404 响应不带 share-state 的 no-store 头；200 分支才带'],
  ['share-state-unbound|$.error|type', '错误体形状不同：我们用 {code,message} 对象，上游用字符串 code'],
  ['share-state-unknown-project|(无路径)|409→404', '同上：项目不存在回 404'],
  ['share-state-unknown-project|(无路径)|missing key', '同上：404 不带 no-store'],
  ['share-state-unknown-project|$.error|type', '同上：错误体形状不同'],
  // app-config：本地不收集遥测，所以没有 telemetry 键（SURFACE：不做遥测上报）。
  ['app-config-get|$.config.telemetry|missing key', '本地版不收集遥测'],
  // 内置项目位置：名字与路径都与上游不同（上游 `.od/projects` + 英文名）。
  // 注：回放对每个用例只报**第一处**差异，这处命中后 path 不会再单独出现在名单里，
  // 所以只登记 name（path 的差异已在 rust/REPLAY.md 写明）。
  ['project-locations-get|$.locations[0].name|value', '内置位置改叫「OpenDesign 项目」，路径为 ~/opendesign（跳过 path 单独登记）'],
  // 空事实目录：上游带云端目录/内置资产，本构建没有。
  ['codex-pets|$.pets|length', '本构建不随包发布宠物资产，列表为空'],
  ['connectors-discovery|$.connectors|length', '不连 Composio 云端，连接器目录为空'],
  // 公告栏：上游经 Cloudflare 代理，带一堆 CDN 头；我们本地直接回同一份空列表。
  ['message-center-public|(无路径)|missing key', '上游经云端代理（Cloudflare 头/cookie/缓存头），本地直接回 JSON'],
  ['message-center-public|(无路径)|text', '上游 content-type 还带 charset，本地单值'],
  ['message-center-public|(无路径)|extra key', '本地响应带 ETag，上游这次没带（代理层差异）'],
  // `conversations/:cid` 上游没有 GET 路由，回的是 express 默认 HTML 404；
  // 我们按 API 约定回 JSON 404（状态码一致），头也不同。
  ['conversation-get-missing|(无路径)|missing key', '上游走 express 默认 HTML 404（带 CSP/nosniff），本地回 JSON 404'],
  ['conversation-get-missing|(无路径)|text', '上游 body 是 HTML，本地是 JSON；状态码都是 404'],
  ['conversation-get-missing|(无路径)|extra key', '本地响应带 ETag，上游 express 默认 404 不带'],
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
