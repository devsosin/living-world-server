//! 스태미나 고정 값 (D-005, 모두 계측 후 조정하는 가설).

/// 달리는 동안 게임 분당 줄어드는 양 (최대 100 이면 50분 달린다).
pub const RUN_DRAIN_PER_MINUTE: u32 = 2;

/// 걷는 동안 게임 분당 차오르는 양.
pub const WALK_RECOVERY_PER_MINUTE: u32 = 1;

/// 멈춰 쉬는 동안 게임 분당 차오르는 양.
pub const IDLE_RECOVERY_PER_MINUTE: u32 = 3;
