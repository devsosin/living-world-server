//! 거친 5단계 (0~4): 값 구간 0~19·20~39·40~59·60~79·80~100. 경계에서 `TIER_HYSTERESIS` 이상 넘어야 바뀌어 알림이 깜빡이지 않는다.

use super::constants::{TIER_COUNT, TIER_HYSTERESIS, TIER_WIDTH};

/// 값만으로 정한 단계 (히스테리시스 없음).
pub fn tier_of(value: f64) -> u8 {
    let tier = (value.max(0.0) / TIER_WIDTH).floor();
    (tier as u8).min(TIER_COUNT - 1)
}

/// 지금 단계 `current` 에서 `value` 로 바뀐 뒤의 단계: 위 경계는 `+2` 이상, 아래 경계는 `−2` 이하여야 넘는다.
pub fn next_tier(current: u8, value: f64) -> u8 {
    let mut tier = current.min(TIER_COUNT - 1);
    while tier + 1 < TIER_COUNT && value >= TIER_WIDTH * f64::from(tier + 1) + TIER_HYSTERESIS {
        tier += 1;
    }
    while tier > 0 && value <= TIER_WIDTH * f64::from(tier) - TIER_HYSTERESIS {
        tier -= 1;
    }
    tier
}
