//! 부대 관리 계약: 슬롯 상한·사기·정산 예상 (design/15 "PHASE 2 계약 초안", design/24).

mod army;
mod growth;
mod job;
mod upkeep;

pub use army::{ArmyView, DEFAULT_MORALE, UnitView};
pub use growth::{BondReason, UnitSkillDef, UnitSkillKind, UnitSkillState};
pub use job::{
    JobPromotionView, JobSummary, PromoteBlock, PromotionCount, PromotionProgress, UnitJobView,
};
pub use living_world_domain::unit::DEFAULT_BOND;
pub use upkeep::{MoraleReason, UpkeepPreview, UpkeepShortfall};

#[cfg(test)]
mod tests;
