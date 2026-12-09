// 给 replay 用的对齐数据种一条会话：录制用例里的 conversationId 必须在本仓库里存在。
// 用法：node logs/seed-align-conversation.cjs
const Database = require('D:/open-design/node_modules/.pnpm/better-sqlite3@12.10.0/node_modules/better-sqlite3');
const db = new Database('D:/opendesign-lite/logs/align-data/opendesign.db');

const cols = db.prepare('PRAGMA table_info(conversations)').all().map((c) => c.name);
console.log('conversations cols:', cols.join(','));

db.prepare(
  `INSERT OR IGNORE INTO conversations (id, project_id, title, session_mode, created_at, updated_at)
   VALUES ('e4ad82e5-095d-4455-8ea4-1eef1adfcff2', 'align-probe-1', NULL, 'design', 1796239650171, 1796239650171)`,
).run();
console.log(db.prepare('SELECT id, project_id FROM conversations').all());
db.close();
