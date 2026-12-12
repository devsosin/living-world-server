//! 성공률 식.

use super::constants::{
    MAX_CAPTURE_CHANCE, MIN_CAPTURE_CHANCE, MISSING_HP_WEIGHT, TAMING_SKILL_WEIGHT,
};
use super::profile::TameProfile;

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
