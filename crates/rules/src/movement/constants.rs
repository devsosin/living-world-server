//! 이동·조우 고정 값 (밸런스 가설).

/// 도착 지점 위험도 1 당 조우 확률 (위험도 3 → 30%). 곱셈 오차를 피하려 백분율 정수로 둔다.
pub const ENCOUNTER_PERCENT_PER_DANGER: u32 = 10;
