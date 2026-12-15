//! 부대 일일 정산·사기 (design/24, D-033 A). 순수 계산이다: 입력 상태를 받아 새 상태와 변화 목록을 돌려준다.

mod constants;
mod morale;
mod settle;

pub use constants::{MORALE_ABSENT_BELOW, MORALE_NORMAL_AT};
pub use morale::{BattleMorale, apply_battle_morale, battle_ready, morale_percent, morale_stats};
pub use settle::{
    MoraleCause, MoraleChange, UpkeepInput, UpkeepNeed, UpkeepOutcome, settle_upkeep, upkeep_need,
};
