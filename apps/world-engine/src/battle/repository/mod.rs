//! 진행 중 전투의 레지스트리 (메모리).

mod registry;

pub use registry::BattleRegistry;
pub(super) use registry::{BattleHandle, Message};
