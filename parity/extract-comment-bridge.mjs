// 从上游 `apps/web/src/runtime/comment-bridge.ts` 抽取评论桥的注入脚本文本。
//
//   node --import tsx extract-comment-bridge.mjs
//
// 为什么要跑上游源码：`injectCommentBridge` 内部拼接了 contracts 的
// `ANNOTATED_SELECTOR_HELPERS`、`COMMENT_IDENTITY_HELPERS` 与模式开关；
// 手抄这 3 万字脚本必然漂移。上游 web 侧没有可用构建产物，所以用 tsx
// 直接加载 TS 源码，拿到逐字节输出。构建期用 Node 允许，运行时零 Node。
import { writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { injectCommentBridge } from 'file:///D:/open-design/apps/web/src/runtime/comment-bridge.ts';

const OUT = 'D:/opendesign-lite/crates/od-comment-bridge/assets';
const FIXTURE =
  '<!DOCTYPE html>\n<html><head><title>t</title></head><body><div data-od-id="hero">hi</div></body></html>\n';

mkdirSync(OUT, { recursive: true });

const off = injectCommentBridge(FIXTURE, false);
const on = injectCommentBridge(FIXTURE, true);

/** 切出注入的 `<script data-od-comment-bridge>…</script>` 块。 */
function block(document) {
  const start = document.indexOf('<script data-od-comment-bridge>');
  if (start < 0) throw new Error('没有注入块');
  const end = document.indexOf('</script>', start);
  if (end < 0) throw new Error('注入块没有闭合');
  return document.slice(start, end + '</script>'.length);
}

const blockOff = block(off);
const blockOn = block(on);
if (blockOn !== blockOff.replace('var commentEnabled = false;', 'var commentEnabled = true;')) {
  throw new Error('开/关两态不只差 commentEnabled 一个开关，需重新检查插值');
}

writeFileSync(join(OUT, 'comment-bridge.html'), blockOff);
process.stdout.write(`comment-bridge.html  ${blockOff.length} chars\n`);
process.stdout.write(`模式差异：仅 commentEnabled 开关（已校验）\n`);
