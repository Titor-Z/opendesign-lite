// 凭据扫描：公开仓库的最后一道闸。
//
// 为什么放在 CI 而不是只靠人工：`data/`、日志、会话录制都不入库，但
// `parity/*.jsonl`、`docs/` 里的示例、临时脚本里的 `--token xxx` 很容易漏。
// 这里只做「高置信度模式」匹配，不追求查全（查全会淹没在误报里）。
//
// 命中即失败，并打印 `文件:行:模式名`；不打印命中内容本身，避免把密钥二次打到日志里。
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/// 高置信度凭据模式（名字 + 正则）。
const PATTERNS = [
  ['OpenAI/Anthropic 风格密钥', /\bsk-[A-Za-z0-9_-]{20,}/],
  ['GitHub Token', /\b(ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}/],
  ['GitHub 细粒度 Token', /\bgithub_pat_[A-Za-z0-9_]{20,}/],
  ['Slack Token', /\bxox[baprs]-[A-Za-z0-9-]{10,}/],
  ['Google API Key', /\bAIza[0-9A-Za-z_-]{20,}/],
  ['AWS Access Key', /\bAKIA[0-9A-Z]{16}\b/],
  ['私钥', /-----BEGIN [A-Z ]*PRIVATE KEY-----/],
  ['带口令的连接串', /\b[a-z]+:\/\/[^\s/@:]+:[^\s/@]{6,}@[a-z0-9.-]+/i],
];

/// 这些文件名无论内容如何都不该入库。
const FORBIDDEN_NAMES = [/^\.env(\..+)?$/, /^id_(rsa|ed25519|ecdsa)$/, /\.pem$/, /\.p12$/, /\.pfx$/];

/// 二进制/大文件跳过（凭据只可能出现在文本里）。
const SKIP_EXTENSIONS = new Set([
  '.png', '.jpg', '.jpeg', '.gif', '.webp', '.ico', '.icns', '.woff', '.woff2', '.ttf',
  '.mp4', '.webm', '.mp3', '.wav', '.zip', '.gz', '.tar', '.db', '.sqlite', '.pdf',
]);
const MAX_BYTES = 2 * 1024 * 1024;

/// 已跟踪文件列表（用 git 而不是遍历目录：只扫会进仓库的东西）。
function trackedFiles() {
  const output = execFileSync('git', ['ls-files', '-z'], { cwd: ROOT, encoding: 'buffer' });
  return output
    .toString('utf8')
    .split('\0')
    .filter((entry) => entry.length > 0);
}

const findings = [];
for (const relative of trackedFiles()) {
  const name = path.basename(relative);
  if (FORBIDDEN_NAMES.some((pattern) => pattern.test(name))) {
    findings.push(`${relative}:1:文件名本身不该入库`);
    continue;
  }
  if (SKIP_EXTENSIONS.has(path.extname(relative).toLowerCase())) continue;
  const absolute = path.join(ROOT, relative);
  let stat;
  try {
    stat = fs.statSync(absolute);
  } catch {
    continue;
  }
  if (!stat.isFile() || stat.size > MAX_BYTES) continue;
  const text = fs.readFileSync(absolute, 'utf8');
  const lines = text.split('\n');
  for (let index = 0; index < lines.length; index += 1) {
    for (const [label, pattern] of PATTERNS) {
      if (pattern.test(lines[index])) {
        findings.push(`${relative}:${index + 1}:${label}`);
        break;
      }
    }
  }
}

if (findings.length > 0) {
  console.error(`[secrets] 发现 ${findings.length} 处疑似凭据（公开仓库前必须清理）：`);
  for (const finding of findings.slice(0, 50)) console.error(`  - ${finding}`);
  process.exit(1);
}

console.log('[secrets] 通过：已跟踪文件里没有高置信度凭据');
