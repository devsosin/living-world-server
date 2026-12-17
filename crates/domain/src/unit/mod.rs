//! 부대 구성원(유닛)과 부대(슬롯 상한은 레벨 함수).

mod army;
mod constants;
mod errors;
mod formation;
mod growth;
mod job;
mod pending;
mod service;
mod skill;
mod slots;
mod stat_sheet;
mod tactic;
mod tavern;
mod types;
mod upkeep;

pub use army::Army;
pub use constants::{
    ARMY_SLOT_LEVELS_PER_SLOT, ARMY_SLOT_LIMIT, ARMY_SLOT_MAX, DEFAULT_BOND, DEFAULT_MORALE,
    JOB_TIER_MAX, JOB_TIMIDITY_DEFAULT, JOB_TIMIDITY_MAX, MORALE_MAX, PENDING_LIMIT,
    PROMOTE_LAPSE_FREE_DAYS, PROMOTE_MIN_MORALE, RARITY_CAP_PERCENT, RARITY_GROWTH_PERCENT,
    RARITY_MAX_TIER, RARITY_POINT_PERMILLE, RARITY_PRICE_PERCENT, RECRUIT_RARITY_PERMILLE,
};
pub use errors::ArmyError;
pub use formation::{FormationCell, GridCell};
pub use growth::UnitGrowth;
pub use job::{JobLine, SkillOrderError, UnitJobDef, unit_job};
pub use pending::PendingTamed;
pub use service::UnitService;
pub use skill::{UNIT_SKILLS, UnitSkillDef, unit_skill_of, unlocked_skill_ids};
pub use slots::slot_cap;
pub use stat_sheet::{UnitAllocateError, UnitRarity, UnitStatEntry, UnitStatSheet};
pub use tactic::Tactic;
pub use tavern::{MercenaryPreset, Tavern};
pub use types::{Unit, UnitKind, UnitStatus};
pub use upkeep::UnitUpkeep;

#[cfg(test)]
mod tests;
