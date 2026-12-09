// Vite 入口：取代上游的 Next 壳（apps/web/app 只有 5 个文件，本质是 SPA 壳）。
//
// 上游 web/src 里 next/* 的引用为 0，所以这里只需要：别名 + publicDir + 代理。
//
// 两个别名细节，都是踩过坑的：
// 1. 必须是「目录前缀」而不是「文件」——上游大量使用 @open-design/contracts/analytics
//    这类子路径导入，只精确映射到 index.ts 会在构建时报 unresolved import。
// 2. 用一条通用规则覆盖全部 @open-design/* 包，避免一个个补：每补一个包就是一次构建失败。
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
// 身份常量：与 Rust 侧同读仓库根 project.config.toml，见 docs/Identity.md。
import { readIdentity } from '../parity/lib/identity.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const vendor = resolve(here, '../web-vendor');
const identity = readIdentity(resolve(here, '..'));

export default defineConfig({
  plugins: [react()],
  publicDir: resolve(vendor, 'apps/web/public'),
  // 编译期替换品牌/身份字串：web-vendor 里的补丁点只引用这两个全局常量，
  // 改名时只改 project.config.toml，不再动 vendor 代码（LM-014 / LM-015）。
  define: {
    __OD_MCP_SERVER_NAME__: JSON.stringify(identity.get('mcp.serverName')),
    __OD_CLI_NAME__: JSON.stringify(identity.get('cli.bin')),
    __OD_PRODUCT_NAME__: JSON.stringify(identity.get('product.name')),
  },
  resolve: {
    alias: [
      // 所有 workspace 包 → 上游源码的只读副本（含子路径导入）。
      {
        find: /^@open-design\/([a-z][a-z0-9-]*)(\/.*)?$/,
        replacement: resolve(vendor, 'packages') + '/$1/src$2',
      },
      // 前端源码别名（上游 tsconfig 的 `@/*`）。
      { find: /^@\//, replacement: resolve(vendor, 'apps/web/src') + '/' },
    ],
  },
  server: {
    port: 5173,
    // 开发期把 API 转给 Rust 服务（阶段 B 之后改成同源托管，不再需要）。
    proxy: { '/api': { target: 'http://127.0.0.1:7456', changeOrigin: true } },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    sourcemap: false,
  },
});
