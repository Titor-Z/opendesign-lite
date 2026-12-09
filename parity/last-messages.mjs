// 查询会话消息并打印最近若干条的正文摘要（便于人工核对"续跑是否丢上下文"）。
//   node parity/last-messages.mjs <projectId> <conversationId> [count]
const base = 'http://127.0.0.1:7456';
const [projectId, conversationId, countRaw] = process.argv.slice(2);
const count = Number(countRaw ?? '3');

const response = await fetch(
  `${base}/api/projects/${encodeURIComponent(projectId)}/conversations/${encodeURIComponent(conversationId)}/messages`,
);
const payload = await response.json();
const messages = (payload.messages ?? []).filter((m) => (m.content ?? '').trim());
const recent = messages.slice(-count);
for (const message of recent) {
  const events = message.eventsJson ? JSON.parse(message.eventsJson) : [];
  const kinds = events.map((event) => event.kind).join(',');
  process.stdout.write(
    `\n===== ${message.role} (${message.content.length} 字) kinds=[${kinds}] produced=${message.producedFilesJson ? 'yes' : 'no'} =====\n`,
  );
  process.stdout.write(`${message.content.slice(0, 900)}\n`);
}
