// 按「回合结构」清理 pinning bug 的重复行（结构判据，不看内容）。
//
// 正常 transcript 是 user → assistant 交替。bug 产生的形状是：
//   user(UUID)  user(服务端生成)  assistant(pinned, UUID)  assistant(服务端生成)
// 所以判据只有一条：**服务端生成形态的行，紧邻的前一行 role 相同** → 它是重复行。
// 这样「用户连发两句同样的话」不会被误删（那种情况前一行是 assistant 或空）。
//
// 用法：node parity/dedupe-messages.cjs <db> [--apply]
const Database = require('D:/open-design/node_modules/.pnpm/better-sqlite3@12.10.0/node_modules/better-sqlite3');
const fs = require('fs');

const file = process.argv[2];
const apply = process.argv.includes('--apply');
if (!file) {
  console.error('用法：node parity/dedupe-messages.cjs <db> [--apply]');
  process.exit(2);
}
if (apply) {
  const backup = `${file}.bak-${Date.now()}`;
  fs.copyFileSync(file, backup);
  console.log(`备份：${backup}`);
}

const db = new Database(file);
const rows = db
  .prepare('SELECT id, conversation_id, role, content, position, run_id FROM messages ORDER BY conversation_id, position')
  .all();

const generated = (row) =>
  new RegExp(`^${row.conversation_id.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}-\\d+-\\d+$`).test(row.id);

const doomed = [];
let previous = null;
for (const row of rows) {
  const sameConversation = previous && previous.conversation_id === row.conversation_id;
  if (generated(row) && sameConversation && previous.role === row.role) {
    doomed.push({ row, previous });
  }
  previous = row;
}

console.log(`总行数 ${rows.length}，判定为重复 ${doomed.length} 条`);
for (const { row, previous } of doomed) {
  console.log(
    `  删 ${row.id}（前一行 ${previous.id}，同为 ${row.role}）：${row.content.slice(0, 24).replace(/\n/g, ' ')}…`,
  );
}
if (!apply) {
  console.log('（预演；加 --apply 才真删）');
  db.close();
  process.exit(0);
}
const remove = db.prepare('DELETE FROM messages WHERE id = ?');
db.transaction((items) => items.forEach(({ row }) => remove.run(row.id)))(doomed);
console.log(`已删除 ${doomed.length} 条，剩余 ${db.prepare('SELECT COUNT(*) AS n FROM messages').get().n} 条`);
db.close();
