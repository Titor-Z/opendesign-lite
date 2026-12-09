// brief 端到端探针：collect → 取回 briefDraftId/nonce → confirm，确认两个工具在同一会话内闭环。
//
//   node parity/probe-brief.mjs
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { binaryPath } from './lib/identity.mjs';

const child = spawn(binaryPath(), ['mcp', '--port', '7499'], { stdio: ['pipe', 'pipe', 'inherit'] });
const lines = createInterface({ input: child.stdout });
const pending = new Map();
lines.on('line', (line) => {
  const message = JSON.parse(line);
  const resolver = pending.get(message.id);
  if (resolver) {
    pending.delete(message.id);
    resolver(message);
  }
});

let nextId = 0;
function request(method, params) {
  const id = ++nextId;
  child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
  return new Promise((resolve) => pending.set(id, resolve));
}

await request('initialize', { protocolVersion: '2024-11-05', clientInfo: { name: 'probe' } });
const listed = await request('tools/list', {});
const names = listed.result.tools.map((tool) => tool.name);
process.stdout.write(`工具 ${names.length} 个；含 collect_brief=${names.includes('collect_brief')} confirm_brief=${names.includes('confirm_brief')}\n`);

const collected = await request('tools/call', {
  name: 'collect_brief',
  arguments: { artifactType: 'website', projectTitle: 'Launch', locale: 'zh-CN' },
});
const draft = collected.result.structuredContent;
const confirmed = await request('tools/call', {
  name: 'confirm_brief',
  arguments: {
    briefDraftId: draft.briefDraftId,
    nonce: draft.nonce,
    answers: {
      'website.goal': ['sell-service'],
      'website.scope': ['rich-single-page'],
      'website.character': ['warm-human'],
    },
  },
});
const summary = confirmed.result.structuredContent;
process.stdout.write(`brief 决策项 ${draft.questions.length} 个；确认后 complete=${summary.complete}\n`);
process.stdout.write(`${summary.summary.replace(/\n/g, ' | ')}\n`);

const badNonce = await request('tools/call', {
  name: 'confirm_brief',
  arguments: { briefDraftId: draft.briefDraftId, nonce: 'wrong', answers: {} },
});
process.stdout.write(`错误 nonce 被拒：${badNonce.result.isError === true}\n`);
child.stdin.end();
child.kill();
