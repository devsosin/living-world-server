//! 활동별 스태미나 변화.

use living_world_domain::character::Stamina;
use living_world_domain::time::SECONDS_PER_MINUTE;

use super::constants::{IDLE_RECOVERY_PER_MINUTE, RUN_DRAIN_PER_MINUTE, WALK_RECOVERY_PER_MINUTE};

/// 스태미나에 영향을 주는 활동.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Run,
    Walk,
    Idle,
}

/// `pace` 로 `seconds` 게임 초를 보낸 뒤의 스태미나 (분당 비율 × 초 ÷ 60, 내림).
pub fn stamina_after(stamina: Stamina, pace: Pace, seconds: u64) -> Stamina {
    match pace {
        Pace::Run => stamina.drained(amount(RUN_DRAIN_PER_MINUTE, seconds)),
        Pace::Walk => stamina.recovered(amount(WALK_RECOVERY_PER_MINUTE, seconds)),
        Pace::Idle => stamina.recovered(amount(IDLE_RECOVERY_PER_MINUTE, seconds)),
    }
}

/// 지금 스태미나로 달릴 수 있는 시간 (게임 초, 올림). 이 시간이 지나면 정확히 0 이 된다.
pub fn run_seconds_until_empty(stamina: Stamina) -> u64 {
    (u64::from(stamina.current) * SECONDS_PER_MINUTE).div_ceil(u64::from(RUN_DRAIN_PER_MINUTE))
}

/// 이어 붙인 활동들(`pace`, 게임 초)을 차례로 보낸 뒤의 스태미나. 소수 부분을 활동마다 버리지 않고 끝에서 한 번만 내린다:
/// 짧게 달리고 걷기를 바꿔 치르면 비용이 0 이 되는 것(켜고 끄기 연타)을 막는다.
pub fn stamina_over(start: Stamina, spans: impl IntoIterator<Item = (Pace, u64)>) -> Stamina {
    let units = stamina_units_over(start, spans);
    Stamina {
        current: u32::try_from(units / SECONDS_PER_MINUTE).unwrap_or(u32::MAX),
        max: start.max,
    }
}

/// `stamina_over` 의 소수 부분을 버리기 전 값 (1/60 점 단위).
pub fn stamina_units_over(start: Stamina, spans: impl IntoIterator<Item = (Pace, u64)>) -> u64 {
    let per_minute = |pace| match pace {
        Pace::Run => RUN_DRAIN_PER_MINUTE,
        Pace::Walk => WALK_RECOVERY_PER_MINUTE,
        Pace::Idle => IDLE_RECOVERY_PER_MINUTE,
    };
    let ceiling = u64::from(start.max) * SECONDS_PER_MINUTE;
    let mut units = u64::from(start.current) * SECONDS_PER_MINUTE;
    for (pace, seconds) in spans {
        let change = u64::from(per_minute(pace)) * seconds;
        units = match pace {
            Pace::Run => units.saturating_sub(change),
            Pace::Walk | Pace::Idle => units.saturating_add(change).min(ceiling),
        };
    }
    units
}

/// 남은 스태미나(1/60 점 단위)로 달릴 수 있는 시간 (게임 초, 올림).
pub fn run_seconds_until_units_empty(units: u64) -> u64 {
    units.div_ceil(u64::from(RUN_DRAIN_PER_MINUTE))
}

fn amount(per_minute: u32, seconds: u64) -> u32 {
    let total = u64::from(per_minute) * seconds / SECONDS_PER_MINUTE;
    u32::try_from(total).unwrap_or(u32::MAX)
}
