//! 스태미나 규칙 (D-005): 달리면 줄고 걷거나 쉬면 찬다. 바닥나는 시각은 계산으로 미리 안다
//! (거절 없이 자동으로 걷기로 돌아가는 근거). 시각·난수 없이 초 단위 길이만 받는 순수 함수다.

mod constants;
mod effects;
mod pace;

pub use constants::{
    FULL_RUN_DRAIN_PERCENT, IDLE_RECOVERY_PER_MINUTE, RUN_DRAIN_PER_MINUTE,
    WALK_RECOVERY_PER_MINUTE,
};
pub use effects::{run_drain_percent, stamina_max_of};
pub use pace::{
    Pace, run_seconds_until_empty, run_seconds_until_units_empty, stamina_after, stamina_over,
    stamina_units_over,
};

#[cfg(test)]
mod tests;
