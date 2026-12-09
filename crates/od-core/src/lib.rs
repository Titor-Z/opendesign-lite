//! 提示词渲染、skill 选择、craft 注入与设计系统匹配。
//!
//! 对应上游 `apps/daemon/src/craft.ts` 与 `packages/contracts/src/prompts/`。
//! 本层不做 IO：文件内容由调用方读入，函数只做确定性变换。

pub mod craft;
pub mod design_files_hint;
