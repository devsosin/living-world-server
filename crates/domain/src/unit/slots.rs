//! 지휘 슬롯 상한 (D-034 A): `min(12, 8 + 레벨 ÷ 3)`, 소수 버림.

use super::constants::{ARMY_SLOT_LEVELS_PER_SLOT, ARMY_SLOT_LIMIT, ARMY_SLOT_MAX};

/// 플레이어 레벨 `level`(0 은 1 로 본다)의 지휘 슬롯 상한. 레벨 1 = 8, 레벨 10 = 11, 레벨 12 이상 = 12.
pub fn slot_cap(level: u32) -> usize {
    let extra = usize::try_from(level.max(1) / ARMY_SLOT_LEVELS_PER_SLOT).unwrap_or(ARMY_SLOT_MAX);
    ARMY_SLOT_LIMIT.saturating_add(extra).min(ARMY_SLOT_MAX)
}
