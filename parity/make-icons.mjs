// 从 `icons/_raw/<尺寸>.png` 组装 Tauri 需要的图标文件。
//
// 为什么自己写而不用 `cargo tauri icon`：那条路要先把 tauri-cli 编译一遍
// （数百个 crate），而 ICO/ICNS 都是「头 + 若干 PNG」的简单容器，直接拼更划算，
// 也让 CI 少一个安装步骤。
//
// 产物（`crates/od-desktop/icons/`）：
//   icon.ico            Windows：16/24/32/48/64/128/256 多尺寸（PNG 压缩条目，Vista+ 支持）
//   icon.icns           macOS：16/32/128/256/512/1024
//   32x32.png           Tauri 配置里引用
//   128x128.png         同上
//   128x128@2x.png      同上（= 256）
//   icon.png            Linux
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ICONS = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'crates', 'od-desktop', 'icons');
const RAW = path.join(ICONS, '_raw');

/// 读一张原始 PNG；缺失说明缩图步骤没跑。
function png(size) {
  const file = path.join(RAW, `${size}.png`);
  if (!fs.existsSync(file)) {
    throw new Error(`缺少 ${file}；先跑 scripts/make-icons.ps1 生成缩图`);
  }
  return fs.readFileSync(file);
}

/// 组装 ICO：`ICONDIR` + 每项 16 字节目录项 + PNG 数据。
function buildIco(sizes) {
  const images = sizes.map((size) => ({ size, bytes: png(size) }));
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type = icon
  header.writeUInt16LE(images.length, 4);
  const entries = [];
  let offset = 6 + images.length * 16;
  for (const image of images) {
    const entry = Buffer.alloc(16);
    // 256 在这个字段里写 0（旧规范只有 1 字节）。
    entry.writeUInt8(image.size >= 256 ? 0 : image.size, 0);
    entry.writeUInt8(image.size >= 256 ? 0 : image.size, 1);
    entry.writeUInt8(0, 2); // 调色板颜色数
    entry.writeUInt8(0, 3); // reserved
    entry.writeUInt16LE(1, 4); // color planes
    entry.writeUInt16LE(32, 6); // bits per pixel
    entry.writeUInt32LE(image.bytes.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += image.bytes.length;
    entries.push(entry);
  }
  return Buffer.concat([header, ...entries, ...images.map((image) => image.bytes)]);
}

/// 组装 ICNS：`icns` + 总长 + 若干「类型 + 长度 + PNG」块。
function buildIcns(entries) {
  const chunks = entries.map(({ type, size }) => {
    const bytes = png(size);
    const chunk = Buffer.alloc(8);
    chunk.write(type, 0, 'ascii');
    chunk.writeUInt32BE(bytes.length + 8, 4);
    return Buffer.concat([chunk, bytes]);
  });
  const body = Buffer.concat(chunks);
  const header = Buffer.alloc(8);
  header.write('icns', 0, 'ascii');
  header.writeUInt32BE(body.length + 8, 4);
  return Buffer.concat([header, body]);
}

/// ICNS 的尺寸类型表（每个类型对应一个固定像素尺寸）。
const ICNS_TYPES = [
  ['icp4', 16],
  ['icp5', 32],
  ['ic07', 128],
  ['ic08', 256],
  ['ic09', 512],
  ['ic10', 1024],
];

const icoPath = path.join(ICONS, 'icon.ico');
const icnsPath = path.join(ICONS, 'icon.icns');
fs.writeFileSync(icoPath, buildIco([16, 24, 32, 48, 64, 128, 256]));
fs.writeFileSync(icnsPath, buildIcns(ICNS_TYPES.map(([type, size]) => ({ type, size }))));

// Tauri 配置直接引用的文件名（与 `cargo tauri icon` 的产物命名一致）。
const aliases = [
  ['32x32.png', 32],
  ['128x128.png', 128],
  ['128x128@2x.png', 256],
  ['icon.png', 512],
  ['Square30x30Logo.png', 32],
  ['Square44x44Logo.png', 48],
  ['Square71x71Logo.png', 64],
  ['Square89x89Logo.png', 128],
  ['Square107x107Logo.png', 128],
  ['Square142x142Logo.png', 256],
  ['Square150x150Logo.png', 256],
  ['Square284x284Logo.png', 512],
  ['Square310x310Logo.png', 512],
  ['StoreLogo.png', 64],
];
for (const [name, size] of aliases) {
  fs.copyFileSync(path.join(RAW, `${size}.png`), path.join(ICONS, name));
}

console.log(`[icons] icon.ico ${fs.statSync(icoPath).size} B / icon.icns ${fs.statSync(icnsPath).size} B`);
console.log(`[icons] 另写出 ${aliases.length} 个 PNG 尺寸别名`);
