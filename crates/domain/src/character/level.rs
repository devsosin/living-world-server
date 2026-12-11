//! 레벨 ↔ 누적 경험치 곡선.

use super::constants::{EXP_STEP, MAX_LEVEL};

/// 레벨 `level` 의 시작 경험치.
pub fn exp_for_level(level: u32) -> u64 {
    let steps = u64::from(level.saturating_sub(1));
    EXP_STEP * steps * steps
}

/// 누적 경험치가 가리키는 레벨 (`MAX_LEVEL` 상한).
pub fn level_for_exp(exp: u64) -> u32 {
    let mut level = 1;
    while level < MAX_LEVEL && exp >= exp_for_level(level + 1) {
        level += 1;
    }
    level
}
