//! 스태미나 고정 값 (D-005, 모두 계측 후 조정하는 가설).

/// 달리는 동안 게임 분당 줄어드는 양 (최대 100 이면 50분 달린다).
pub const RUN_DRAIN_PER_MINUTE: u32 = 2;

/// 걷는 동안 게임 분당 차오르는 양.
pub const WALK_RECOVERY_PER_MINUTE: u32 = 1;

/// 멈춰 쉬는 동안 게임 분당 차오르는 양.
pub const IDLE_RECOVERY_PER_MINUTE: u32 = 3;

/// 달리기 소모를 깎지 않은 기준 배율 (%).
pub const FULL_RUN_DRAIN_PERCENT: u32 = 100;

/// 퍼센트 배율의 100% (정수 계산 단위).
pub const PERCENT: u32 = 100;

/// 소수 부분까지 센 스태미나 1점의 단위 수: 분당 비율 × 초(60) × 퍼센트(100).
pub const UNITS_PER_POINT: u64 = 6_000;
