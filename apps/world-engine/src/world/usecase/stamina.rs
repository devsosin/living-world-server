//! 스태미나 장부 (D-005): 이동 중에는 `Travel` 의 수단 시간표가 값을 정하고, 멈춰 있으면 마지막으로 확정한 값에서
//! 시간이 흐른 만큼 쉬며 찬다. 확정은 이동이 끝나는 순간(도착·취소·조우 정지)에 한다.

use living_world_domain::character::{Character, Stamina};
use living_world_domain::time::GameTime;
use living_world_rules::stamina::{Pace, stamina_after, stamina_max_of};

use super::activity;
use crate::world::types::WorldState;

/// `now` 의 스태미나: 이동 중이면 이동 시간표, 아니면 확정값에서 쉰 만큼 회복한 값.
pub(in crate::world) fn current(state: &WorldState, now: GameTime) -> Stamina {
    let stamina = match &state.travel {
        Some(travel) => travel.stamina_at(now),
        None => rested(state, now),
    };
    fitted(state, stamina)
}

/// 최대치를 지금 캐릭터의 값(체력 + 걷기 단련 가산)으로 맞춘다. 최대치가 늘어도 현재값은 그대로이고(공짜 충전 없음), 줄면 잘린다.
fn fitted(state: &WorldState, stamina: Stamina) -> Stamina {
    let max = stamina_max_of(&state.character);
    Stamina {
        current: stamina.current.min(max),
        max,
    }
}

/// 이동을 시작·변경하기 위해 규칙에 넘길 캐릭터: 스태미나가 `now` 의 값으로 맞춰져 있다.
pub(in crate::world) fn character_at(state: &WorldState, now: GameTime) -> Character {
    let mut character = state.character.clone();
    character.stamina = Some(current(state, now));
    character
}

/// 이동이 `at` 에 끝난 순간의 스태미나를 확정한다 (이동 중일 때만 부른다. 이동을 지우기 전에).
pub(in crate::world) fn settle(state: &mut WorldState, at: GameTime) {
    if let Some(travel) = &state.travel {
        let (walk, run) = travel.pace_seconds_at(at);
        state.character.stamina = Some(fitted(state, travel.stamina_at(at)));
        state.stamina_mark = at;
        activity::walked(state, at, walk, run);
    }
}

fn rested(state: &WorldState, now: GameTime) -> Stamina {
    let stored = state
        .character
        .stamina
        .unwrap_or_else(|| Stamina::full(stamina_max_of(&state.character)));
    stamina_after(stored, Pace::Idle, now.seconds_since(state.stamina_mark))
}
