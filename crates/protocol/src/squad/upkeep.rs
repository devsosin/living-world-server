//! 일일 정산 예상과 사기 변화 사유 (D-033).

use serde::{Deserialize, Serialize};

/// 모자라는 양.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpkeepShortfall {
    pub wage: u32,
    pub food: u32,
}

/// `army.upkeep_preview`: 다음 정산에 필요한 급여·식량과 보유량.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpkeepPreview {
    pub wage_total: u32,
    pub food_needed: u32,
    pub gold: u32,
    pub food: u32,
    pub shortfall: UpkeepShortfall,
}

/// `unit_morale_changed.reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoraleReason {
    /// 급여·식량 모두 충족.
    Upkeep,
    /// 급여 체불.
    Unpaid,
    /// 식량 부족.
    Starved,
    BattleWon,
    BattleLost,
}
