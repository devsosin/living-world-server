//! 성공률 식.

use super::constants::{
    MAX_CAPTURE_CHANCE, MIN_CAPTURE_CHANCE, MISSING_HP_WEIGHT, TAMING_SKILL_WEIGHT,
    TIMIDITY_CAPTURE_LIMIT, TIMIDITY_CAPTURE_PIVOT, TIMIDITY_CAPTURE_WEIGHT,
};
use super::profile::TameProfile;

/// 종 겁에 따른 성공률 보정 `(50 − timidity) × 0.002`, ±0.10 로 자른다 (D-143). 겁 많은 개체가 더 어렵다.
pub fn timidity_capture_modifier(timidity: u32) -> f64 {
    let gap = f64::from(TIMIDITY_CAPTURE_PIVOT) - f64::from(timidity);
    (gap * TIMIDITY_CAPTURE_WEIGHT).clamp(-TIMIDITY_CAPTURE_LIMIT, TIMIDITY_CAPTURE_LIMIT)
}

/// `p = clamp(종 기본률 + (1 − HP 비율) × 0.5 + 조련 스킬 × 0.02 − 대상 저항, 0.05, 0.95)`.
/// `hp_ratio` 는 대상의 현재 HP 비율(0.0..=1.0 로 자른다). 계산할 수 없는 값(NaN)은 하한으로 본다.
pub fn capture_chance(profile: &TameProfile, hp_ratio: f64, taming_skill: u32) -> f64 {
    let missing_hp = 1.0 - hp_ratio.clamp(0.0, 1.0);
    let raw = profile.base_rate
        + missing_hp * MISSING_HP_WEIGHT
        + f64::from(taming_skill) * TAMING_SKILL_WEIGHT
        - profile.resistance;
    if raw.is_nan() {
        return MIN_CAPTURE_CHANCE;
    }
    raw.clamp(MIN_CAPTURE_CHANCE, MAX_CAPTURE_CHANCE)
}
