//! 부대 구성원(유닛)과 부대(슬롯 상한 8).

mod army;
mod constants;
mod errors;
mod pending;
mod tactic;
mod types;

pub use army::Army;
pub use constants::PENDING_LIMIT;
pub use errors::ArmyError;
pub use pending::PendingTamed;
pub use tactic::Tactic;
pub use types::{Unit, UnitKind, UnitStatus};

#[cfg(test)]
mod tests;
