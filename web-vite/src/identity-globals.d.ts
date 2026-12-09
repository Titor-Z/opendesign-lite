// 身份全局常量的类型声明。
//
// `web-vite/vite.config.ts` 会在构建期把这些常量替换成字面量（值来自
// 仓库根 `project.config.toml`，见 `docs/Identity.md`）。这里只声明类型，
// 运行时不存在同名变量——所以只能在 **web-vendor 的补丁点**里引用，
// 且必须与 vite define 的键名一一对应。
declare const __OD_MCP_SERVER_NAME__: string;
declare const __OD_CLI_NAME__: string;
declare const __OD_PRODUCT_NAME__: string;
