// 从**上游运行中的 daemon** 抽取 URL 预览桥脚本，落到资产文件。
//
//   node extract-preview-bridges.mjs [port]     # 默认 7472
//
// 为什么取运行时输出而不是源码：`src`/`dist` 的模板字面量里仍有
// `${COMMENT_IDENTITY_HELPERS}`、`${commentSelectorClaimsIdentity.toString()}`
// 这类插值，而 `.toString()` 拿到的是**编译后**的函数文本（引号与类型都已变）。
// 复刻这套求值只能得到近似值，因此直接取上游对 `/raw?...odPreviewBridge=<name>`
// 的真实响应，把注入块整段切下来 —— 这就是逐字节真值。
//
// 前置：上游 daemon 在跑，且 `D:/open-design/.od/projects/align-probe-1/probe.html`
// 存在（见 parity/verify-preview-bridges.mjs 的说明）。
import { writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';

const PORT = process.argv[2] ?? '7472';
const BASE = `http://127.0.0.1:${PORT}`;
const FILE = '/api/projects/align-probe-1/raw/probe.html';
const OUT = 'D:/opendesign-lite/crates/od-preview-bridge/assets';

const MARKERS = {
  scroll: 'data-od-url-scroll-bridge',
  selection: 'data-od-url-selection-bridge',
  snapshot: 'data-od-url-snapshot-bridge',
};

mkdirSync(OUT, { recursive: true });

for (const [name, marker] of Object.entries(MARKERS)) {
  const html = await (await fetch(`${BASE}${FILE}?odPreviewBridge=${name}`)).text();
  const start = html.indexOf(`<script ${marker}`);
  if (start < 0) throw new Error(`${name}: 响应里没有注入块`);
  // 桥脚本注入在 `</body>` 之前；切到 body 闭合处即为完整块。
  const end = html.indexOf('</body>', start);
  if (end < 0) throw new Error(`${name}: 找不到 <body> 闭合位置`);
  const block = html.slice(start, end).replace(/\r\n/g, '\n');
  if (!block.endsWith('</script>')) {
    throw new Error(`${name}: 切出来的块不以 </script> 结尾：${JSON.stringify(block.slice(-40))}`);
  }
  writeFileSync(join(OUT, `${name}.html`), block);
  process.stdout.write(`${name}.html  ${block.length} chars\n`);
}
