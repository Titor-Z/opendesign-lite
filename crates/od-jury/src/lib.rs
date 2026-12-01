//! 评审：Design Jury 状态机、协议解析、打分与持久化。
//!
//! 对应上游 `apps/daemon/src/critique/`。当前已移植协议解析层（`v1`），
//! 状态机与持久化见 `rust/MAP.md` 的 `od-jury` 行。

pub mod contract;
pub mod orchestrator;
pub mod ratchet;
pub mod scoreboard;
pub mod v1;
