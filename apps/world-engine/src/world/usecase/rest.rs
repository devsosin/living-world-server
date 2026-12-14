//! 휴식 (SRV-61): `rest` 로 시작해 HP·MP 가 가득 차면(예약 작업) 끝나고, 이동·전투가 시작되면 끊긴다.
//! 회복량은 `recovery` 가 시간으로 계산하므로 휴식 중에 주기 작업은 없다.

use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionAccepted, ActionJobId, ErrorCode, EventBody, RestEndReason, RestView,
};
use living_world_rules::recovery::{Activity, RestError, RestState, can_rest};
use living_world_rules::skill::SkillEvent;

use super::change::Rejection;
use super::emit::emit;
use super::{recovery, skills, text, view};
use crate::clock::ClockReading;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// `rest`: 지금 자리에서 쉬기 시작한다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
) -> Result<ActionAccepted, Rejection> {
    let at = now.game_time;
    begin(state, at)
        .map_err(|error| Rejection::new(ErrorCode::InvalidAction, error.to_string()))?;
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, at),
    })
}

/// 지금 `rest` 를 요청할 수 있는가.
pub(super) fn available(state: &WorldState, now: GameTime) -> bool {
    check(state, now).is_ok()
}

fn check(state: &WorldState, now: GameTime) -> Result<RestState, RestError> {
    can_rest(
        &state.map,
        &state.character.position,
        activity(state),
        recovery::current(state, now),
        &recovery::units_current(state, now),
        now,
    )
}

/// 지금 하는 일: 이동 중, 쉬는 중, 아니면 가만히 서 있다.
fn activity(state: &WorldState) -> Activity {
    if state.travel.is_some() {
        Activity::Moving
    } else if state.rest.is_some() {
        Activity::Resting
    } else {
        Activity::Still
    }
}

fn begin(state: &mut WorldState, now: GameTime) -> Result<(), RestError> {
    let rest = check(state, now)?;
    recovery::commit(state, now);
    state.rest = Some(rest);
    state.jobs.schedule(rest.full_at, JobKind::RestEnd);
    emit(
        state,
        text::rest_started(rest.place),
        EventBody::RestStarted {
            place: rest.place,
            started_at_seconds: rest.started_at,
            full_at_seconds: rest.full_at,
            hp: state.character.hp,
            mp: state.character.mp,
        },
    );
    Ok(())
}

/// 쉬는 중이면 `now` 까지 회복한 값을 확정하고 끊는다 (이동·전투 시작). 쉬는 중이 아니면 아무 일도 없다.
pub(super) fn interrupt(state: &mut WorldState, now: GameTime, reason: RestEndReason) {
    if state.rest.is_some() {
        finish(state, now, reason);
    }
}

/// 완료 작업 처리: 예정 시각에 가득 찼음을 확정한다. 낡은 예약(이미 끊긴 휴식)은 무시한다.
pub(super) fn complete(state: &mut WorldState, due: GameTime) {
    if state.rest.is_some_and(|rest| rest.full_at == due) {
        finish(state, due, RestEndReason::Completed);
    }
}

fn finish(state: &mut WorldState, at: GameTime, reason: RestEndReason) {
    let started_below = state.rest.map(|rest| rest.start_hp_percent);
    recovery::commit(state, at);
    state.rest = None;
    state.jobs.cancel(JobKind::RestEnd);
    emit(
        state,
        text::rest_ended(reason),
        EventBody::RestEnded {
            reason,
            hp: state.character.hp,
            mp: state.character.mp,
        },
    );
    // 크게 다친 채 쉬기 시작해 끝까지 쉬었다면 응급처치를 깨달을 수 있다 (도중에 끊으면 세지 않는다).
    if reason == RestEndReason::Completed
        && let Some(hp_percent) = started_below
    {
        skills::on_event(state, SkillEvent::RestEnded { hp_percent });
    }
}

/// 스냅샷 `rest`: 쉬는 중일 때만 있다.
pub(super) fn view(state: &WorldState) -> Option<RestView> {
    state.rest.map(|rest| RestView {
        place: rest.place,
        started_at_seconds: rest.started_at,
        full_at_seconds: rest.full_at,
    })
}
