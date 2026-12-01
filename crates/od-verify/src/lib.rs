//! 验收：写盘证据、交付有效性、截断与未完成判定、提问即否决。
//!
//! 对应上游 `run-write-evidence.ts`、`question-form-detect.ts` 与
//! `contracts/api/run-completeness.ts`。当前已移植 question-form 判定，
//! 其余条目见 `rust/ACCEPTANCE.md` 的「3 验收」。

pub mod chat_protocol;
pub mod done_marker;
pub mod od_card;
pub mod question_form;
pub mod run_completeness;
