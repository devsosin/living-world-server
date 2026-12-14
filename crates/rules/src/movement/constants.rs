//! 이동·조우 고정 값 (밸런스 가설).

/// 경로 위험도 1 당 조우 확률 (위험도 3 → 30%). 곱셈 오차를 피하려 백분율 정수로 둔다.
pub const ENCOUNTER_PERCENT_PER_DANGER: u32 = 10;

/// 위험도 상한 (지역·경로 위험도 1~5).
pub const MAX_DANGER: u8 = 5;

/// 영토 안정도가 이 값 미만이면 불안정하다 (점령 직후 30 에서 시작해 회복하며 풀린다) — 가설, SRV-41.
pub const UNSTABLE_STABILITY: u8 = 40;
/// 불안정한 지역의 위험도 가산.
pub const UNSTABLE_DANGER_BONUS: u8 = 1;

/// 이동 중 조우 판정 주기 (게임 분). 판정 위치의 위험도로 매번 한 번 굴린다.
pub const ENCOUNTER_INTERVAL_MINUTES: u32 = 10;

/// 전투가 끝난 뒤 조우 판정을 건너뛰는 시간 (게임 분, D-006).
pub const ENCOUNTER_COOLDOWN_MINUTES: u32 = 20;
