// 真值生成：从上游源码里**切片**出 `formatDesignFilesWorkspaceHint` 及其辅助函数，
// 再实际执行它，产出 golden。
//
//   node --experimental-transform-types parity/cwd-hint-harness.mjs
//
// 为什么要切片：上游 `chat-prompt-inputs.ts` 顶层还引用了 `../prompts/research-contract.js`
// 等模块（源码里是 TS，扩展名却写成 .js），Node 的 transform-types 不做扩展名重映射，
// 直接 import 整个文件会 ERR_MODULE_NOT_FOUND。切片只取这几个纯函数，文本仍然是上游原文。
import { readFileSync, writeFileSync } from 'node:fs';

const UPSTREAM = 'D:/open-design/apps/daemon/src/runtimes/chat-prompt-inputs.ts';
const SLICE = 'D:/opendesign-lite/parity/.cwd-hint-slice.ts';

const source = readFileSync(UPSTREAM, 'utf8');
const start = source.indexOf('const DESIGN_FILES_HINT_FOLDER_LIMIT');
if (start < 0) throw new Error('找不到 DESIGN_FILES_HINT_FOLDER_LIMIT');
const functionStart = source.indexOf('export function formatDesignFilesWorkspaceHint', start);
if (functionStart < 0) throw new Error('找不到 formatDesignFilesWorkspaceHint');

// 从函数开头扫花括号，找到它的真实结尾。
let depth = 0;
let index = source.indexOf('{', functionStart);
let end = -1;
for (; index < source.length; index += 1) {
  const char = source[index];
  if (char === '{') depth += 1;
  else if (char === '}') {
    depth -= 1;
    if (depth === 0) {
      end = index + 1;
      break;
    }
  }
}
if (end < 0) throw new Error('函数括号不平衡');

// 类型别名与入口类型也要一起带上（它们在别处定义）。
const typeBlock = `
type DesignFilesHintEntry = {
  name?: string;
  path?: string;
  kind?: string;
  type?: string;
  size?: number;
};
`;

writeFileSync(SLICE, `${typeBlock}\n${source.slice(start, end)}\n`, 'utf8');

const { formatDesignFilesWorkspaceHint } = await import('file:///D:/opendesign-lite/parity/.cwd-hint-slice.ts');

const cases = [
  { name: 'empty-directory', cwd: 'D:\\data\\projects\\p1', files: [], folders: [] },
  {
    name: 'small-project',
    cwd: 'D:\\data\\projects\\p2',
    files: [
      { name: 'index.html', kind: 'html', size: 1024 },
      { name: 'styles.css', kind: 'css', size: 2048 },
      { name: 'logo.png', kind: 'image', size: 1536 * 1024 },
    ],
    folders: [
      { name: 'assets', kind: 'folder' },
      { name: 'pages', kind: 'folder' },
    ],
  },
  {
    name: 'over-limits',
    cwd: '/tmp/projects/p3',
    files: Array.from({ length: 82 }, (_, index) => ({ name: `file-${index}.html`, kind: 'html', size: index })),
    folders: Array.from({ length: 42 }, (_, index) => ({ name: `folder-${index}`, kind: 'folder' })),
  },
  { name: 'empty-cwd', cwd: '   ', files: [], folders: [] },
];

const out = cases.map((entry) => ({
  ...entry,
  hint: formatDesignFilesWorkspaceHint(entry.cwd, entry.files, entry.folders),
}));

process.stdout.write(`${JSON.stringify(out, null, 2)}\n`);
