// 身份配置读取器：把仓库根的 `project.config.toml` 读成扁平字段表。
//
// 为什么不引依赖：这个文件只有「4 个节 + 十来个标量键」的形态，Node 24 没有内置
// TOML 解析器，而为了读 12 行键值就引入 `smol-toml` 之类依赖不划算。
// 所以这里手写一个**只认我们实际用到语法**的解析器，并在遇到不认识的写法时直接抛错，
// 避免「静默读不到值 → 用兜底值 → 名字悄悄不一致」这种最难查的故障。
//
// 支持的语法（足够覆盖 project.config.toml）：
//   [section]
//   key = "string"
//   key = 123
//   # 注释
// 不支持：内联表、数组、多行字符串、跨行。遇到就抛错，让人改用简单写法。
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/// 仓库根：本文件位于 `<root>/parity/lib/identity.mjs`。
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
/// 身份配置的固定文件名。
const CONFIG_FILE = 'project.config.toml';

/// 身份配置读取器。实例化即解析，之后用 `get(键)` 取值。
export class IdentityConfig {
  /// @param {string} [root] 仓库根，默认由本文件位置推导
  constructor(root = ROOT) {
    this.root = root;
    this.file = path.join(root, CONFIG_FILE);
    this.sections = this.#parse(fs.readFileSync(this.file, 'utf8'));
  }

  /// 解析 TOML 文本；只实现「标量键 + 节」两种形态。
  #parse(text) {
    const sections = new Map();
    let current = '';
    const lines = text.split('\n');
    // 逐行扫描：index + 行内容，行号用于报错定位。
    lines.forEach((rawLine, index) => {
      const line = rawLine.trim();
      if (line === '' || line.startsWith('#')) return;
      const section = line.match(/^\[([A-Za-z0-9_.-]+)\]$/);
      if (section) {
        current = section[1];
        if (!sections.has(current)) sections.set(current, new Map());
        return;
      }
      const pair = line.match(/^([A-Za-z0-9_-]+)\s*=\s*(.+)$/);
      if (!pair) {
        throw new Error(`${CONFIG_FILE} 第 ${index + 1} 行无法解析：${line}`);
      }
      const [, key, rawValue] = pair;
      if (!sections.has(current)) sections.set(current, new Map());
      sections.get(current).set(key, this.#literal(rawValue, index + 1));
    });
    return sections;
  }

  /// 把右侧字面量转成 JS 值：只接受带引号的字符串与整数。
  #literal(rawValue, lineNo) {
    const value = rawValue.trim();
    const quoted = value.match(/^"((?:[^"\\]|\\.)*)"$/);
    const decorated = value.match(/^'((?:[^'\\]|\\.)*)'$/);
    if (quoted) return quoted[1].replace(/\\(.)/g, '$1');
    if (decorated) return decorated[1];
    if (/^-?\d+$/.test(value)) return Number(value);
    throw new Error(`${CONFIG_FILE} 第 ${lineNo} 行只支持字符串或整数：${value}`);
  }

  /// 取一个「节.键」字段。缺失即抛错，绝不返回 undefined 让调用方静默兜底。
  get(field) {
    const [section, key] = field.split('.');
    const bucket = this.sections.get(section);
    const value = bucket?.get(key);
    if (value === undefined) throw new Error(`${CONFIG_FILE} 缺少字段 ${field}`);
    return value;
  }

  /// 该字段是否被声明过（用于「可选键」的校验脚本）。
  has(field) {
    const [section, key] = field.split('.');
    return this.sections.get(section)?.has(key) === true;
  }

  /// 全部字段的四字形（`产品名 版本`），日志与验收脚本用。
  describe() {
    return `${this.get('product.name')} ${this.get('product.version')}`;
  }
}

/// 便捷入口：默认读仓库根那份配置。
export function readIdentity(root) {
  return new IdentityConfig(root);
}

/// 仓库根路径，其它 parity 脚本拼路径时复用。
export const repoRoot = ROOT;

/// 可执行文件路径：`<root>/target/<profile>/<cli.bin><ext>`。
///
/// Windows 加 .exe，其它平台不加——脚本里不再出现写死的可执行文件名。
/// **产物不存在时直接抛错**：静默回落到别的 profile 或别的名字，正是
/// 「跑到的到底是 debug 还是 release」「跑到的到底是哪个构建」这类问题的根源。
export function binaryPath(profile = 'debug', root = ROOT) {
  const config = readIdentity(root);
  const ext = process.platform === 'win32' ? '.exe' : '';
  const bin = config.get('cli.bin');
  const full = path.join(root, 'target', profile, `${bin}${ext}`);
  if (!fs.existsSync(full)) {
    const flag = profile === 'release' ? '--release' : '';
    throw new Error(
      `缺少可执行文件：${full}\n` +
        `请先构建：cargo build -p od-server ${flag}`.trim() +
        `\n（debug 与 release 是两个独立产物，本脚本只认 ${profile}）`,
    );
  }
  return full;
}
