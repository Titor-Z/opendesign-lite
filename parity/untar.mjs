// 解 tar.gz：coreutils 的 tar 读不了这种归档，改用 zlib + 手工解析 tar 头。
import { createWriteStream, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { gunzipSync } from 'node:zlib';

const archive = process.argv[2];
const outDir = process.argv[3];
const buffer = gunzipSync(readFileSync(archive));

let offset = 0;
let extracted = 0;
while (offset + 512 <= buffer.length) {
  const header = buffer.subarray(offset, offset + 512);
  // 全零块表示归档结束。
  if (header.every((byte) => byte === 0)) break;

  const rawName = header.subarray(0, 100).toString('utf8').replace(/\0.*$/, '');
  const sizeText = header.subarray(124, 136).toString('ascii').replace(/\0.*$/, '').trim();
  const size = Number.parseInt(sizeText || '0', 8) || 0;
  const type = String.fromCharCode(header[156] || 48);

  const dataStart = offset + 512;
  const data = buffer.subarray(dataStart, dataStart + size);

  if ((type === '0' || type === '\0') && rawName.length > 0) {
    const target = join(outDir, rawName);
    mkdirSync(dirname(target), { recursive: true });
    createWriteStream(target).end(data);
    extracted += 1;
    process.stdout.write(`${rawName} (${size} 字节)\n`);
  }

  // 头部 + 数据，都按 512 对齐。
  offset = dataStart + Math.ceil(size / 512) * 512;
}

process.stdout.write(`共解出 ${extracted} 个文件\n`);
