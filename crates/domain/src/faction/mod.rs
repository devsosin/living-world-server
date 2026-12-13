//! 세력: 식량·병력 두 자원과 외교 상태 (D-008 최소 모델).

mod constants;
mod errors;
mod types;

pub use constants::{DEFAULT_TROOPS_CAP, FACTION_FOOD_MAX};
pub use errors::FactionError;
pub use types::{Diplomacy, DiplomacyEntry, Faction, FactionResources};

#[cfg(test)]
mod tests;
