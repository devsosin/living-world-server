//! 진행 중 전투의 레지스트리와 접속자 수 (메모리).

mod presence;
mod registry;

pub use registry::BattleRegistry;
pub(super) use registry::{BattleHandle, Message};
