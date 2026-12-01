// 影子对跑：同一批请求同时打上游 Node daemon 与 Rust 服务，比对结果。
//
//   node shadow.mjs --a http://127.0.0.1:8787 --b http://127.0.0.1:8788
//
// 一致性口径（严格到字节）：
//   * 状态码必须相同
//   * Content-Type 必须相同（去掉 charset 后比较大小写不敏感的 type/subtype）
//   * 响应体逐字节相同；JSON 体按解析后的值深比较（键顺序无关）
//
// 退出码：0 = 全部一致（或全部跳过），1 = 有不一致。
import { readFileSync } from 'node:fs';

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index >= 0 && args[index + 1] !== undefined ? args[index + 1] : fallback;
};

const baseA = option('a', 'http://127.0.0.1:8787');
const baseB = option('b', 'http://127.0.0.1:8788');
const casesPath = option('cases', 'shadow-cases.json');

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases ?? [];
const only = option('only', null);

function mediaType(contentType) {
  if (!contentType) return '';
  return contentType.split(';')[0].trim().toLowerCase();
}

function bytesEqual(left, right) {
  if (left.length !== right.length) return false;
  for (let index = 0; index < left.length; index += 1) {
    if (left[index] !== right[index]) return false;
  }
  return true;
}

function jsonEqual(leftBytes, rightBytes) {
  try {
    return JSON.stringify(sortKeys(JSON.parse(leftBytes.toString('utf8'))))
      === JSON.stringify(sortKeys(JSON.parse(rightBytes.toString('utf8'))));
  } catch {
    return null;
  }
}

function sortKeys(value) {
  if (Array.isArray(value)) return value.map(sortKeys);
  if (value !== null && typeof value === 'object') {
    return Object.fromEntries(
      Object.keys(value).sort().map((key) => [key, sortKeys(value[key])]),
    );
  }
  return value;
}

async function hit(base, testCase) {
  const url = `${base}${testCase.path}`;
  const init = { method: testCase.method ?? 'GET', headers: testCase.headers ?? {} };
  if (testCase.body !== undefined) {
    init.body = typeof testCase.body === 'string' ? testCase.body : JSON.stringify(testCase.body);
    init.headers = { 'content-type': 'application/json', ...init.headers };
  }
  try {
    const response = await fetch(url, init);
    const buffer = Buffer.from(await response.arrayBuffer());
    return {
      status: response.status,
      contentType: response.headers.get('content-type') ?? '',
      body: buffer,
    };
  } catch (error) {
    return { status: 0, contentType: '', body: Buffer.from(String(error)) };
  }
}

function compare(testCase, left, right) {
  const problems = [];
  if (left.status !== right.status) {
    problems.push(`status ${left.status} != ${right.status}`);
  }
  if (mediaType(left.contentType) !== mediaType(right.contentType)) {
    problems.push(`content-type ${mediaType(left.contentType)} != ${mediaType(right.contentType)}`);
  }
  if (!bytesEqual(left.body, right.body)) {
    const asJson = jsonEqual(left.body, right.body);
    if (asJson !== true) problems.push('body differs');
  }
  return problems;
}

let considered = 0;
let matched = 0;
let skipped = 0;
const failures = [];

for (const testCase of cases) {
  const label = `${testCase.method ?? 'GET'} ${testCase.path}`;
  if (only !== null && !label.includes(only)) continue;
  if (testCase.skip === true) {
    skipped += 1;
    continue;
  }
  considered += 1;
  const [left, right] = await Promise.all([hit(baseA, testCase), hit(baseB, testCase)]);
  const problems = compare(testCase, left, right);
  if (problems.length === 0) {
    matched += 1;
  } else {
    failures.push({ label, problems });
  }
}

const rate = considered === 0 ? 1 : matched / considered;
process.stdout.write(
  `${JSON.stringify(
    {
      compared: considered,
      matched,
      skipped,
      rate: Number(rate.toFixed(4)),
      failures,
    },
    null,
    2,
  )}\n`,
);
process.exitCode = failures.length === 0 ? 0 : 1;
