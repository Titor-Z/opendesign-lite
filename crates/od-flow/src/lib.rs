//! 调度与控制层。
//!
//! 对应上游 `apps/daemon/src/strategies/`。当前已移植流式前端
//! （`protocol` / `marker_stream` / `legacy_filter`），状态机与任务存储
//! 见 `rust/MAP.md` 的 `od-flow` 行。

pub mod legacy_filter;
pub mod marker_stream;
pub mod protocol;
