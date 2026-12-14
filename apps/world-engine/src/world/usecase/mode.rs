//! 이동 중 수단 전환 (D-005): 플레이어의 `set_move_mode` 와 스태미나 바닥 자동 걷기.
//! 경로는 다시 찾지 않고 `Travel::with_mode` 가 남은 구간의 속도·도착 시각만 다시 계산한다.

use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionRequest, ErrorCode, EventBody, ModeSwitch, MoveMode, MoveModeReason, StateVersion,
};
use living_world_rules::movement::{MovementMode, Travel};

use super::change::{Change, JobEffect, Rejection};
use super::{encounter, nearby};
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// `set_move_mode`: 이동 중에만 받는다. 달리기를 켰는데 스태미나가 바닥이면 걷기로 남고 `stamina_depleted` 로 답한다.
pub(super) fn set(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let invalid = |message: &str| Rejection::new(ErrorCode::InvalidAction, message);
    let wanted = request
        .mode
        .map(MovementMode::from)
        .ok_or_else(|| invalid("mode(walk | run)가 필요하다"))?;
    let travel = state
        .travel
        .as_ref()
        .ok_or_else(|| invalid("이동 중에만 이동 수단을 바꿀 수 있다"))?;
    if travel.mode_at(now) == wanted {
        return Err(invalid("이미 그 이동 수단이다"));
    }
    let changed = travel
        .with_mode(now, wanted)
        .map_err(|error| Rejection::new(ErrorCode::from(&error), error.to_string()))?;
    let mode = changed.mode_at(now);
    let (reason, text) = match (wanted, mode) {
        (MovementMode::Run, MovementMode::Run) => (MoveModeReason::Player, "달리기 시작."),
        (MovementMode::Run, MovementMode::Walk) => {
            (MoveModeReason::StaminaDepleted, "숨이 차서 달릴 수 없다.")
        }
        (MovementMode::Walk, _) => (MoveModeReason::Player, "걷기로 바꿨다."),
    };
    let mut change = Change::instant(
        changed.position(),
        text.to_owned(),
        body(&changed, now, reason),
    );
    change.timing = Some((now, changed.arrives_at()));
    change.job = JobEffect::ChangeMode(changed);
    Ok(change)
}

/// 바뀐 시간표를 진행 상태로 올린다: 도착·판정·전환 예약을 새 시각으로 다시 건다 (바뀌기 전까지의 서술은 먼저 남긴다).
pub(super) fn apply(state: &mut WorldState, now: GameTime, travel: Travel) {
    super::travel_log::evaluate(state, now);
    state.jobs.cancel(JobKind::MoveArrival);
    state.jobs.cancel(JobKind::EncounterCheck);
    state.jobs.cancel(JobKind::ModeSwitch);
    state
        .jobs
        .schedule(travel.arrives_at(), JobKind::MoveArrival);
    state.travel = Some(travel);
    encounter::schedule_next_check(state, now);
    schedule_switch(state, now);
}

/// `after` 뒤 첫 수단 전환(스태미나 바닥)을 예약한다. 이동 중이 아니거나 전환이 없으면 아무것도 하지 않는다.
pub(super) fn schedule_switch(state: &mut WorldState, after: GameTime) {
    let Some((at, _)) = state
        .travel
        .as_ref()
        .and_then(|travel| travel.next_mode_switch(after))
    else {
        return;
    };
    state.jobs.schedule(at, JobKind::ModeSwitch);
}

/// 전환 작업 처리: 스태미나가 바닥나 걷기로 돌아왔음을 확정한다. 낡은 예약(이미 바뀐 이동)은 무시한다.
pub(super) fn on_switch(state: &mut WorldState, due: GameTime) {
    let Some(travel) = state.travel.clone() else {
        return;
    };
    let before = GameTime(due.0.saturating_sub(1));
    if travel.mode_at(before) != MovementMode::Run || travel.mode_at(due) != MovementMode::Walk {
        return;
    }
    nearby::request(state, true);
    state.state_version = StateVersion(state.state_version.0 + 1);
    let body = body(&travel, due, MoveModeReason::StaminaDepleted);
    let text = "숨이 차서 걷기로 돌아왔다.".to_owned();
    state.events.append(state.state_version, text, body);
    schedule_switch(state, due);
}

fn body(travel: &Travel, at: GameTime, reason: MoveModeReason) -> EventBody {
    EventBody::MoveModeChanged {
        mode: MoveMode::from(travel.mode_at(at)),
        reason,
        arrives_at_seconds: travel.arrives_at(),
        stamina: travel.stamina_at(at),
        mode_switch: travel
            .next_mode_switch(at)
            .map(|(at_seconds, mode)| ModeSwitch {
                at_seconds,
                mode: MoveMode::from(mode),
            }),
    }
}
