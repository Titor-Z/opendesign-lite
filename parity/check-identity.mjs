// 校验「身份配置 ↔ 各消费方」一致。
//
// 背景：Cargo 无法从外部文件读 `[[bin]] name`，前端构建也无法理解 Rust 常量，
// 所以 `project.config.toml` 只能是「声明式唯一来源 + 校验兜底」。
// 这个脚本就是那个兜底：任何一方偷偷写了另一个名字，提交前就会被拦下。
//
// 用法：node parity/check-identity.mjs [--verbose]
//   --verbose  打印每一条通过的检查
import fs from 'node:fs';
import path from 'node:path';
import { readIdentity, repoRoot } from './lib/identity.mjs';

const VERBOSE = process.argv.includes('--verbose');
const identity = readIdentity();

/// 检查结果收集器：失败的项全部列出来再退出，避免改一处跑一次。
class Report {
  constructor() {
    this.failures = [];
    this.checks = 0;
  }

  /// 一项检查：`ok` 为假时记账。
  expect(label, ok, detail) {
    this.checks += 1;
    if (ok) {
      if (VERBOSE) process.stdout.write(`  ok  ${label}\n`);
      return;
    }
    this.failures.push(detail ? `${label}：${detail}` : label);
  }

  /// 文件存在时的条件检查：目标还没实现就跳过，避免半成品阶段永远红。
  expectWhenPresent(file, label, predicate) {
    const full = path.join(repoRoot, file);
    if (!fs.existsSync(full)) {
      if (VERBOSE) process.stdout.write(`  --  ${label}（${file} 尚未创建，跳过）\n`);
      return;
    }
    const text = fs.readFileSync(full, 'utf8');
    const detail = predicate(text);
    this.expect(`${label}（${file}）`, detail === null, detail ?? undefined);
  }

  /// 输出并返回退出码。
  finish() {
    if (this.failures.length === 0) {
      process.stdout.write(`身份一致性检查通过（${this.checks} 项）：${identity.describe()}\n`);
      return 0;
    }
    process.stderr.write(`身份一致性检查失败 ${this.failures.length} 项：\n`);
    for (const failure of this.failures) process.stderr.write(`  - ${failure}\n`);
    process.stderr.write(`\n配置：project.config.toml；改名步骤见 docs/Identity.md\n`);
    return 1;
  }
}

/// 读一个仓库内文件；缺失返回 null。
function readRepoFile(relative) {
  const full = path.join(repoRoot, relative);
  return fs.existsSync(full) ? fs.readFileSync(full, 'utf8') : null;
}

const report = new Report();
const bin = identity.get('cli.bin');
const serverName = identity.get('mcp.serverName');
const scheme = identity.get('mcp.resourceScheme');

// 1. 配置自身：必填字段齐全，且端口是合法整数。
for (const field of [
  'product.name',
  'product.version',
  'cli.bin',
  'mcp.serverName',
  'mcp.resourceScheme',
  'server.port',
  'server.dataDir',
  'server.projectRoot',
]) {
  report.expect(`配置字段 ${field}`, identity.has(field) && identity.get(field) !== '');
}
const port = identity.get('server.port');
report.expect('server.port 是 1~65535 的整数', Number.isInteger(port) && port > 0 && port < 65536, String(port));

// 1. Cargo 的 [[bin]] name 必须与 cli.bin 相同（Cargo 读不了外部配置，只能靠这里兜住）。
const promptBin = identity.get('cli.promptBin');
const rootCargo = readRepoFile('Cargo.toml');
if (rootCargo !== null) {
  const rootBin = rootCargo.match(/\[\[bin\]\][\s\S]*?name\s*=\s*"([^"]+)"/)?.[1];
  report.expect(
    'Cargo.toml（根 crate）的 [[bin]] name 等于 cli.promptBin',
    rootBin === promptBin,
    `Cargo 是 ${rootBin ?? '（未声明）'}，配置是 ${promptBin}`,
  );
}

const cargo = readRepoFile('crates/od-server/Cargo.toml');
if (cargo === null) {
  report.expect('crates/od-server/Cargo.toml 存在', false);
} else {
  const binName = cargo.match(/\[\[bin\]\][\s\S]*?name\s*=\s*"([^"]+)"/)?.[1];
  report.expect(
    'Cargo.toml 的 [[bin]] name 等于 cli.bin',
    binName === bin,
    `Cargo 是 ${binName ?? '（未声明）'}，配置是 ${bin}`,
  );
}

// 3. Rust 侧读取配置（build.rs 生成 OUT_DIR/identity.rs）。
report.expectWhenPresent('crates/od-server/build.rs', 'build.rs 读取 project.config.toml', (text) =>
  text.includes('project.config.toml') ? null : '未引用 project.config.toml',
);
report.expectWhenPresent('crates/od-server/src/mcp_install.rs', 'install-info 引用生成的常量', (text) => {
  const usesGenerated = text.includes('identity::MCP_SERVER_NAME') || text.includes('identity::');
  return usesGenerated ? null : '未使用 OUT_DIR/identity.rs 里的常量';
});

// 4. 前端：define 必须从 identity 模块取值，且顶点常量已被 vendor 代码消费。
//    顺序很重要：`vite.config.ts` 注入之前，vendor 里的硬编码是预期状态（改名还没做到前端），
//    此时报错只会制造噪声；所以先看注入有没有落地，再决定要不要查 vendor 消费方。
const viteText = readRepoFile('web-vite/vite.config.ts') ?? '';
const defineReady = viteText.includes('__OD_MCP_SERVER_NAME__');
report.expectWhenPresent('web-vite/vite.config.ts', 'vite.config.ts 注入身份常量', (text) => {
  const usesIdentity = text.includes('parity/lib/identity.mjs');
  if (!usesIdentity) return '未引入 parity/lib/identity.mjs';
  return text.includes('__OD_MCP_SERVER_NAME__') ? null : '未注入 __OD_MCP_SERVER_NAME__';
});
const vendorCheck = (file, label) => {
  if (!defineReady) {
    if (VERBOSE) process.stdout.write(`  --  ${label}（vite define 未注入，跳过）\n`);
    return;
  }
  report.expectWhenPresent(file, label, (text) => {
    const leftovers = [`'open-design'`, `[mcp_servers.open-design]`, `"open-design"`].filter((needle) =>
      text.includes(needle),
    );
    if (leftovers.length > 0) return `仍存在硬编码 MCP 键名：${leftovers.join(' / ')}`;
    return text.includes('__OD_MCP_SERVER_NAME__') ? null : '未使用 __OD_MCP_SERVER_NAME__';
  });
};
vendorCheck('web-vendor/apps/web/src/components/SettingsDialog.tsx', 'SettingsDialog 使用身份常量');
vendorCheck('web-vendor/apps/web/src/components/use-everywhere/agent-guide.ts', 'agent-guide 使用身份常量');

// 5. parity 脚本启动服务时必须走配置里的二进制名，不能写死旧名字。
for (const script of [
  'smoke-served.mjs',
  'journey.mjs',
  'journey-real.mjs',
  'bench.mjs',
  'bench-memory.mjs',
  'bench-runtimes.mjs',
  'replay-guard.mjs',
  'journey-history.mjs',
  'journey-page.mjs',
]) {
  report.expectWhenPresent(`parity/${script}`, '启动路径取自 cli.bin', (text) => {
    const hardcoded = text.includes('od-server.exe') || text.includes('debug/od-server');
    if (hardcoded) return '仍写死 od-server 可执行文件名';
    return text.includes('lib/identity.mjs') ? null : '未引入 parity/lib/identity.mjs';
  });
}

// 6. 文案重写脚本存在时，zh-CN / en 里不应再出现上游的 `od` 命令口径。
report.expectWhenPresent('parity/brand-rewrite.mjs', '文案已按 brand-rewrite 重写', () => {
  const stale = [];
  for (const locale of ['zh-CN', 'en']) {
    const text = readRepoFile(`web-vendor/apps/web/src/i18n/locales/${locale}.ts`);
    if (text === null) {
      stale.push(`${locale} 缺失`);
      continue;
    }
    if (text.includes('`od mcp`') || text.includes('pnpm tools-dev')) stale.push(locale);
  }
  return stale.length === 0 ? null : `以下语言仍保留上游命令口径：${stale.join('、')}`;
});

// 7. 资源命名空间：Rust 侧若已生成常量，必须是配置里的 scheme。
report.expectWhenPresent('crates/od-server/build.rs', 'build.rs 生成 RESOURCE_SCHEME', (text) =>
  text.includes('RESOURCE_SCHEME') ? null : '未生成 RESOURCE_SCHEME 常量',
);
report.expect(`资源命名空间为 ${scheme}`, scheme === 'od');

// 7.5 桌面壳：产品名 / 版本 / 标识符同样来自 `project.config.toml`。
//      安装包的显示名与升级判重都靠这三个值，漂移了只能靠用户反馈发现。
const tauriPath = 'crates/od-desktop/tauri.conf.json';
const tauriText = readRepoFile(tauriPath) ?? '';
let tauriConfig = null;
try {
  tauriConfig = JSON.parse(tauriText);
} catch {
  tauriConfig = null;
}
report.expect(`${tauriPath} 存在且可解析`, tauriConfig !== null, '缺失时改 node parity/sync-tauri-identity.mjs');
if (tauriConfig) {
  const productName = identity.get('product.name');
  const version = identity.get('product.version');
  report.expect(`tauri.conf.json productName 为 ${productName}`, tauriConfig.productName === productName);
  report.expect(`tauri.conf.json version 为 ${version}`, tauriConfig.version === version);
  report.expect(
    'tauri.conf.json identifier 形如 com.<org>.<app>',
    /^com\.[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(tauriConfig.identifier ?? ''),
    `当前值：${tauriConfig.identifier}`,
  );
  // 资源必须整包进安装包：少一棵树就是「装完少一半功能」。
  const resources = tauriConfig.bundle?.resources ?? {};
  const resourceKeys = Array.isArray(resources) ? resources : Object.keys(resources);
  for (const required of ['assets-vendor', 'web-vite/dist']) {
    report.expect(
      `tauri.conf.json 打包了 ${required}`,
      resourceKeys.some((key) => String(key).includes(required)),
    );
  }
}

// 8. 构建产物：旧名字的产物会让「跑的到底是哪个构建」变成谜题，直接判红。
//    （debug 与 release 是两个独立目录，两边都要干净。）
for (const profile of ['debug', 'release']) {
  const dir = path.join(repoRoot, 'target', profile);
  if (!fs.existsSync(dir)) continue;
  const stale = fs
    .readdirSync(dir)
    .filter((name) => /^od-server(\.exe)?$/.test(name));
  report.expect(
    `target/${profile} 里没有旧名产物 od-server`,
    stale.length === 0,
    stale.length > 0 ? `发现 ${stale.join('、')}，这是改名前的构建，删掉以免误启动` : undefined,
  );
}

// release 产物只在性能类脚本需要，缺了不用判红，但要说清楚。
const releaseBin = path.join(repoRoot, 'target', 'release', `${bin}${process.platform === 'win32' ? '.exe' : ''}`);
if (!fs.existsSync(releaseBin)) {
  process.stdout.write(
    `提示：${releaseBin} 尚未构建（性能类脚本需要它）：cargo build -p od-server --release\n`,
  );
}

process.exit(report.finish());
