//! 허수아비 훈련 `train_dummy` (design/33 "수련"): 정착지 훈련장에서 허수아비를 한 번 친다.
//! 타격 한 번은 스태미나 2 와 게임 6초를 쓰고, 근접(검·단검·맨손)은 힘, 지팡이는 지능의 수련 막대를 채운다.
//! 반복 훈련은 스태미나 비용·요청 간격(`ON_COOLDOWN`)·스탯별 하루 +1·레벨별 상한이 막는다. 서버가 처리한 요청만 센다.

use living_world_domain::item::WeaponType;
use living_world_domain::map::LocationKind;
use living_world_domain::stats::StatId;
use living_world_domain::time::GameTime;
use living_world_domain::time::Position;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ErrorCode, EventBody, StateVersion,
};

use super::activity;
use super::change::Rejection;
use super::emit::emit;
use super::{stamina, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 타격 한 번의 스태미나.
pub(super) const STRIKE_STAMINA: u32 = 2;

/// 타격 한 번의 게임 시간 (초). 다음 타격은 이만큼 뒤부터다.
const STRIKE_GAME_SECONDS: u64 = 6;

/// 한 서버에서 같은 캐릭터가 허수아비를 칠 수 있는 최소 실제 간격(초의 절반 = 0.5초): 시간 배율이 커도 초당 2회를 넘지 못한다.
const MIN_REAL_INTERVAL_FACTOR: f64 = 0.5;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::TrainDummy
}

/// 지금 허수아비를 칠 수 있는가 (`available_actions` 후보): 훈련장이 있는 정착지에 정지해 있고 전투·던전 밖이다.
/// 스태미나·요청 간격은 후보에서 거르지 않고 요청 때 거절한다(막대·남은 횟수는 스냅샷 `training`).
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    here(state).then_some(ActionId::TrainDummy)
}

/// 허수아비를 한 번 치고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    _request: &living_world_protocol::ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    if state.battle.is_some() || state.engaging {
        return Err(Rejection::new(
            ErrorCode::InBattle,
            "전투 중에는 훈련할 수 없다",
        ));
    }
    if state.auto_training.is_some() {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "자동 수련 중에는 직접 칠 수 없다",
        ));
    }
    if !here(state) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "훈련장이 있는 정착지에 멈춰 있을 때만 할 수 있다",
        ));
    }
    let weapon = state.character.weapon_type(&state.catalog.items);
    if weapon == Some(WeaponType::Bow) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "활로는 허수아비를 칠 수 없다",
        ));
    }
    if now.game_time.0 < state.character.training.dummy_ready_at {
        return Err(Rejection::new(
            ErrorCode::OnCooldown,
            "허수아비를 너무 빨리 치고 있다",
        ));
    }
    let current = stamina::current(state, now.game_time);
    if current.current < STRIKE_STAMINA {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "스태미나가 모자라다 (쉬어서 회복한다)",
        ));
    }
    strike(state, now.game_time, now.time_scale, weapon, true);
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

/// 타격 한 번을 확정한다 (호출자가 조건·쿨다운·스태미나를 이미 확인했다): 스태미나 소모 → 다음 타격 시각 → 막대.
/// +1 이 난 스탯을 돌려준다. 막대만 움직였으면(`bump_version`) 이벤트 없이 상태 버전만 올려 스냅샷 `training` 을 다시 받게 한다.
pub(super) fn strike(
    state: &mut WorldState,
    at: GameTime,
    time_scale: f64,
    weapon: Option<WeaponType>,
    bump_version: bool,
) -> Vec<StatId> {
    let current = stamina::current(state, at);
    state.character.stamina = Some(current.drained(STRIKE_STAMINA));
    state.stamina_mark = at;
    state.character.training.dummy_ready_at = at.0.saturating_add(strike_interval(time_scale));
    let events = activity::dummy_strike(state, at, weapon);
    if events.is_empty() && bump_version {
        state.state_version = StateVersion(state.state_version.0 + 1);
    }
    let mut gained = Vec::new();
    for (text, body) in events {
        if let EventBody::StatTrained { stat, .. } = &body {
            gained.push(*stat);
        }
        emit(state, text, body);
    }
    gained
}

/// 다음 타격까지의 게임 초: 게임 6초와 실제 0.5초(시간 배율만큼의 게임 초) 중 큰 쪽.
pub(super) fn strike_interval(time_scale: f64) -> u64 {
    let real_floor = (time_scale * MIN_REAL_INTERVAL_FACTOR).ceil();
    STRIKE_GAME_SECONDS.max(real_floor as u64)
}

/// 훈련장이 있는 정착지에 정지해 있고 전투·던전 밖인가.
pub(super) fn here(state: &WorldState) -> bool {
    if state.travel.is_some() || state.character.dungeon_run.is_some() || state.battle.is_some() {
        return false;
    }
    let Position::AtNode { location } = &state.character.position else {
        return false;
    };
    state
        .map
        .locations
        .iter()
        .find(|place| &place.id == location)
        .is_some_and(|place| place.kind == LocationKind::Settlement)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interval_is_the_game_cost_or_half_a_real_second() {
        assert_eq!(strike_interval(6.0), 6);
        assert_eq!(strike_interval(60.0), 30);
        assert_eq!(strike_interval(1.0), 6);
    }
}
