// 列出上游内置资产目录的体积，决定要搬哪些。
import { readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const ROOT = 'D:/open-design';
const CANDIDATES = ['design-systems', 'design-templates', 'skills', 'assets', 'craft', 'templates', 'prompt-templates'];

function measure(dir, depth = 0) {
  let files = 0;
  let bytes = 0;
  let entries = [];
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return { files, bytes };
  }
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (depth > 4) continue;
      const inner = measure(full, depth + 1);
      files += inner.files;
      bytes += inner.bytes;
    } else {
      files += 1;
      try {
        bytes += statSync(full).size;
      } catch {
        // 忽略不可读文件
      }
    }
  }
  return { files, bytes };
}

for (const name of CANDIDATES) {
  const full = join(ROOT, name);
  try {
    if (!statSync(full).isDirectory()) continue;
  } catch {
    continue;
  }
  const { files, bytes } = measure(full);
  process.stdout.write(`${name.padEnd(18)} ${String(files).padStart(6)} 文件  ${(bytes / 1048576).toFixed(1)} MB\n`);
}
