//! 이동·조우 고정 값 (밸런스 가설).

/// 경로 위험도 1 당 조우 확률 (위험도 3 → 30%). 곱셈 오차를 피하려 백분율 정수로 둔다.
pub const ENCOUNTER_PERCENT_PER_DANGER: u32 = 10;

/// 이동 중 조우 판정 주기 (게임 분). 판정 위치의 위험도로 매번 한 번 굴린다.
pub const ENCOUNTER_INTERVAL_MINUTES: u32 = 10;

/// 전투가 끝난 뒤 조우 판정을 건너뛰는 시간 (게임 분, D-006).
pub const ENCOUNTER_COOLDOWN_MINUTES: u32 = 30;
