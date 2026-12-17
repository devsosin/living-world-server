//! 레벨 ↔ 누적 경험치 곡선 (design/33 "경험치 곡선", D-141).

use super::constants::{
    EXP_CUBIC_DIVISOR, EXP_CUBIC_FREE_STEPS, EXP_CUBIC_NUMERATOR, EXP_STEP, MAX_LEVEL,
};

/// 레벨 `level` 의 시작 경험치 = `50 × m² + floor(max(0, m − 9)³ × 5 ÷ 6)` (`m = level − 1`). 레벨 상한을 넘는 입력은 상한으로 본다.
pub fn exp_for_level(level: u32) -> u64 {
    let steps = u64::from(level.clamp(1, MAX_LEVEL).saturating_sub(1));
    let late = steps.saturating_sub(EXP_CUBIC_FREE_STEPS);
    EXP_STEP * steps * steps + late * late * late * EXP_CUBIC_NUMERATOR / EXP_CUBIC_DIVISOR
}

/// 누적 경험치가 가리키는 레벨 (`MAX_LEVEL` 상한). 상한을 넘는 경험치는 쌓이되 레벨은 상한에 머문다.
pub fn level_for_exp(exp: u64) -> u32 {
    // 곡선이 단조 증가라 이진 탐색: exp_for_level(level) <= exp 인 가장 큰 level.
    let (mut low, mut high) = (1, MAX_LEVEL);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if exp_for_level(mid) <= exp {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}
