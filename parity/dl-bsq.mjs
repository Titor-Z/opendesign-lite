import { createWriteStream } from 'node:fs';
import { pipeline } from 'node:stream/promises';
const url = 'https://registry.npmmirror.com/-/binary/better-sqlite3/v12.10.0/better-sqlite3-v12.10.0-node-v127-win32-x64.tar.gz';
const r = await fetch(url);
console.log('status', r.status);
await pipeline(r.body, createWriteStream('D:/opendesign-lite/tmp-bsq.tar.gz'));
console.log('下载完成');
