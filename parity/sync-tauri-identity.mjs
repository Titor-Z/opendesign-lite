// 把 `project.config.toml` 的身份字段同步进 `crates/od-desktop/tauri.conf.json`。
//
// 为什么需要它：Tauri 的配置是 JSON，读不了外部 TOML；而安装包的显示名、升级判重、
// 许可证页上的产品名必须同源。手改 `tauri.conf.json` 就是「改一处忘一处」的老路。
//
// 用法：node parity/sync-tauri-identity.mjs
// 校验：node parity/check-identity.mjs（断言两处一致）
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { IdentityConfig } from './lib/identity.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const CONFIG = path.join(ROOT, 'crates', 'od-desktop', 'tauri.conf.json');

const identity = new IdentityConfig(ROOT);
const productName = identity.get('product.name');
const version = identity.get('product.version');
// 标识符不跟随改名自动变：它一旦发布就被系统用来判重与卸载，
// 改名会让「新版本被当成另一个应用」。首次生成后请手动维护。
const config = JSON.parse(fs.readFileSync(CONFIG, 'utf8'));

const before = { productName: config.productName, version: config.version };
config.productName = productName;
config.version = version;

fs.writeFileSync(CONFIG, `${JSON.stringify(config, null, 2)}\n`, 'utf8');
console.log(
  `[identity] ${before.productName}@${before.version} -> ${productName}@${version}` +
    `（identifier 保持 ${config.identifier}）`,
);
