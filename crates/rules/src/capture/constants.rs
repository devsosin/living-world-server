//! 포획 성공률 수치. 모두 밸런스 가설이다 (design/06 "성공률 식", open-questions 56번).

/// 대상이 잃은 HP 비율(1 − 현재 HP 비율) 하나당 더하는 확률.
pub const MISSING_HP_WEIGHT: f64 = 0.5;
/// 조련 스킬 1 당 더하는 확률.
pub const TAMING_SKILL_WEIGHT: f64 = 0.02;
/// 성공률 하한·상한. 명중률 식과 같은 5%·95%.
pub const MIN_CAPTURE_CHANCE: f64 = 0.05;
pub const MAX_CAPTURE_CHANCE: f64 = 0.95;
/// 겁 1 차이당 성공률 보정 `(50 − timidity) × 0.002` 와 그 한도 (D-143, 겁 많을수록 어렵다).
pub const TIMIDITY_CAPTURE_WEIGHT: f64 = 0.002;
pub const TIMIDITY_CAPTURE_LIMIT: f64 = 0.10;
/// 보정이 0 인 겁 값.
pub const TIMIDITY_CAPTURE_PIVOT: i32 = 50;
