//! 부대 편입 규칙 (design/06 § PHASE 0 슬롯 규칙): 포획 결과 → 유닛, 편입·방생·교체, 보류 개체.
//! 순수 계산이다. 상태(`Army`·`PendingTamed`)는 인자로 받고 새 값을 돌려준다.

mod convert;
mod enlist;
mod errors;
mod pending;
mod promote;
mod release;
mod service;
mod settle;
mod sheet;
mod upkeep;

pub use convert::unit_from_tamed;
pub use enlist::{
    Hire, HireRoll, Recruitment, check_recruit, enlist, rarity_from_unit, recruit, roll_hire,
};
pub use errors::{ArmyCommandError, RecruitError, ReplaceCandidate};
pub use pending::{enlist_pending, release_pending, replace_with_pending};
pub use promote::{
    PromoteError, Promotion, PromotionPlan, check_promote, promote_unit, promotion_plan,
};
pub use release::{dismiss, release, replace};
pub use service::{UnitBattleLog, line_gain, record_battle};
pub use settle::{Settlement, settle_tamed};
pub use sheet::{allocate_unit_stat, refresh_sheet_stats, sheet_attributes, tamed_rarity};
pub use upkeep::{
    BattleMorale, MORALE_ABSENT_BELOW, MORALE_NORMAL_AT, MoraleCause, MoraleChange, UpkeepInput,
    UpkeepNeed, UpkeepOutcome, apply_battle_morale, battle_ready, morale_percent, morale_stats,
    settle_upkeep, upkeep_need,
};

#[cfg(test)]
mod tests;
