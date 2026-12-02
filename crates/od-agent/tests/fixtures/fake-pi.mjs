// 假的 pi：不调模型，只按真实事件形状吐固定序列。
//
// 用途：让「spawn → 读事件 → 过滤 → SSE」这条链可以离线、可重复地端到端验证。
// 事件形状严格照 `parity/pi-session.jsonl` 的真实录制：response → agent_start
// → turn_start → message_update(thinking/text 增量) → turn_end → agent_end → agent_settled。
//
// 通过 OD_PI_LAUNCHER=<本文件> 注入，代码路径与真 pi 完全一致。
import { createInterface } from 'node:readline';

const args = process.argv.slice(2);
const modelIndex = args.indexOf('--model');
const model = modelIndex >= 0 ? args[modelIndex + 1] : '(none)';

const emit = (object) => process.stdout.write(`${JSON.stringify(object)}\n`);

const lines = createInterface({ input: process.stdin });
lines.on('line', (line) => {
  let command;
  try {
    command = JSON.parse(line);
  } catch {
    return;
  }
  if (command.type !== 'prompt') return;

  emit({ id: command.id, type: 'response', command: 'prompt', success: true, data: { disposition: 'started' } });
  emit({ type: 'agent_start' });
  emit({ type: 'turn_start' });
  emit({ type: 'message_update', assistantMessageEvent: { type: 'thinking_start', contentIndex: 0 } });
  emit({ type: 'message_update', usage: { input: 5, output: 1, cacheRead: 0 }, assistantMessageEvent: { type: 'thinking_delta', contentIndex: 0, delta: 'Fake thinking' } });
  emit({ type: 'message_update', usage: { input: 5, output: 2, cacheRead: 0 }, assistantMessageEvent: { type: 'text_start', contentIndex: 0 } });
  emit({ type: 'message_update', usage: { input: 5, output: 3, cacheRead: 0 }, assistantMessageEvent: { type: 'text_delta', contentIndex: 0, delta: `Hello from fake pi (cwd=${process.cwd()})\n` } });
  emit({ type: 'message_update', assistantMessageEvent: { type: 'text_end', contentIndex: 0 } });
  emit({ type: 'turn_end' });
  emit({ type: 'agent_end' });
  emit({ type: 'agent_settled' });
});
