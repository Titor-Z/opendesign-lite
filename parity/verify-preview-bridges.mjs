// 校验抽取出的桥脚本与上游运行时输出逐字节一致。
//
//   node verify-preview-bridges.mjs
//
// 做法：请求上游 `/raw/probe.html?odPreviewBridge=<name>`，把响应切成
// “基线文档”与“注入块”，再确认资产文件是响应的子串，且顺序符合上游。
import { readFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:7472';
const FILE = '/api/projects/align-probe-1/raw/probe.html';
const ASSETS = 'D:/opendesign-lite/crates/od-preview-bridge/assets';

const baseline = await (await fetch(BASE + FILE)).text();
for (const name of ['scroll', 'selection', 'snapshot']) {
  const html = await (await fetch(`${BASE}${FILE}?odPreviewBridge=${name}`)).text();
  const asset = readFileSync(`${ASSETS}/${name}.html`, 'utf8');
  const included = html.includes(asset);
  // 去掉资产与基线后剩下的就是“其他注入”，用来确认没有漏掉别的东西。
  const rest = html.split(asset).join('').split(baseline).join('');
  console.log(
    `${name}: exact=${included}  assetLen=${asset.length}  responseLen=${html.length}  residualLen=${rest.length}`,
  );
  if (!included) {
    let index = 0;
    while (index < asset.length && asset[index] === (rest[index] ?? '')) index += 1;
    console.log(`  第一个不匹配处 asset[${index}] = ${JSON.stringify(asset.slice(index, index + 60))}`);
  }
}
