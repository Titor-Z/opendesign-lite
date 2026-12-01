import { readFileSync, writeFileSync } from 'node:fs';

const DB = 'D:/open-design/apps/daemon/src/db.ts';
const OUT = 'crates/od-server/src/schema.rs';

const source = readFileSync(DB, 'utf8');
const start = source.indexOf('db.exec(`', source.indexOf('function migrate(db: SqliteDb)'));
if (start < 0) throw new Error('找不到 migrate() 里的 db.exec 模板串');
const bodyStart = start + 'db.exec(`'.length;
const end = source.indexOf('`);', bodyStart);
if (end < 0) throw new Error('找不到模板串结尾');
const ddl = source.slice(bodyStart, end);

const tables = [...ddl.matchAll(/CREATE TABLE IF NOT EXISTS\s+(\w+)/g)].map((m) => m[1]);
const indexes = [...ddl.matchAll(/CREATE INDEX IF NOT EXISTS\s+(\w+)/g)].map((m) => m[1]);
const interpolations = [...ddl.matchAll(/\$\{[^}]*\}/g)].map((m) => m[0]);

const alters = [];
const seen = new Set();
for (const match of source.matchAll(/ALTER TABLE (\w+) ADD COLUMN (\w+) ([A-Za-z0-9_(), ]+)/g)) {
  const [, table, column, rest] = match;
  const key = table + '.' + column;
  if (seen.has(key)) continue;
  seen.add(key);
  const type = rest.replace(/[), ]+$/, '').trim();
  alters.push('ALTER TABLE ' + table + ' ADD COLUMN ' + column + ' ' + type);
}

if (process.argv.includes('--write')) {
  const header = [
    '//! 核心建表语句：**照抄**上游 `apps/daemon/src/db.ts` 里 `migrate()` 的 DDL。',
    '//!',
    '//! 为什么照抄而不是「按需建表」：表结构是 CRUD 正确性的主要来源。少一列，',
    '//! 对应路由就会静默返回错误数据；而按需建表意味着每条路由都要单独验证表结构，',
    '//! 那是一份永远补不完的债。',
    '//!',
    '//! 本文件由 `parity/extract-schema.mjs --write` 生成，不要手工编辑。',
    '//!',
    '//! 尚未覆盖（分模块 migrate，按需再抽）：',
    '//! `migrateCritique`（已单独在 `store.rs` 里重建）、`migrateMediaTasks`、',
    '//! `migratePlugins`、`migrateLibrary`、`migrateStrategyTaskStore`、',
    '//! `migrateChatArtifacts`、协同与团队相关的若干 `migrate*`。',
    '',
  ].join('\n');

  const body = [
    '/// 上游 `migrate()` 的 DDL 原文（' + tables.length + ' 张表 / ' + indexes.length + ' 个索引）。',
    'pub const CORE_DDL: &str = r#"' + ddl + '"#;',
    '',
    '/// 核心表名清单，供测试与诊断用。',
    'pub const CORE_TABLES: [&str; ' + tables.length + '] = [' + tables.map((n) => JSON.stringify(n)).join(', ') + '];',
    '',
    '/// 上游在主 DDL 之后补的列（`ALTER TABLE ... ADD COLUMN`），' + alters.length + ' 条。',
    '///',
    '/// 这**不是**可选装饰：上游的 `messages.run_status`、`conversations.session_mode`',
    '/// 等列都只存在于这些 ALTER 里，漏掉就等于表结构缺列。',
    'pub const COLUMN_MIGRATIONS: [&str; ' + alters.length + '] = [',
    ...alters.map((sql) => '    ' + JSON.stringify(sql) + ','),
    '];',
    '',
  ].join('\n');

  writeFileSync(OUT, header + body);
  process.stdout.write('written ' + OUT + '\n');
}

process.stdout.write('表 ' + tables.length + '，索引 ' + indexes.length + '，补列 ' + alters.length + '，插值 ' + interpolations.length + '\n');
