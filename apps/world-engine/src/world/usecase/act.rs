//! 행동 요청 처리: 멱등 키 → 상태 버전 → 규칙 검증 → 상태 변경 → 이벤트 기록 → 응답.

use std::sync::Arc;

use living_world_domain::roamer::RoamerId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, RestEndReason, StateVersion,
};
use living_world_rules::movement::{ResumeMove, Travel};

use super::change::{Change, JobEffect, Rejection};
use super::settle::settle_due;
use super::trip_stats::{self, TripEnd};
use super::{
    army, auto_train, bag, contribute, control, dialogue, dummy, dungeon, encounter, feed,
    formation, growth, investigate, mode, moves, nearby, party, recovery, rest, resume, shop,
    stamina, stats, tavern, travel_log, unit_jobs, unit_skill_order, unit_stats, view,
};
use crate::clock::{Clock, ClockReading};
use crate::world::errors::WorldError;
use crate::world::repository::{Lookup, WorldStore};
use crate::world::roster::Seat;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// 행동 하나를 액터에서 처리한다. 상태가 바뀌는 길은 여기뿐이다.
pub(in crate::world) async fn act(
    seat: impl Into<Seat>,
    clock: Arc<dyn Clock>,
    request: ActionRequest,
) -> Result<ActionAccepted, WorldError> {
    let seat: Seat = seat.into();
    let accepted = seat
        .run(move |state| apply(state, clock.now(), &request))
        .await?;
    seat.store().wake();
    accepted
}

/// 본문을 읽지 못한 요청의 거절 (최신 `state_version` 을 함께 준다).
pub(in crate::world) async fn malformed(store: &WorldStore, detail: String) -> WorldError {
    let message = format!("요청 본문이 올바르지 않다: {detail}");
    match store.run(|state| state.state_version).await {
        Ok(version) => WorldError::rejected(ErrorCode::InvalidAction, message, version),
        Err(error) => error,
    }
}

/// 검증 순서: 멱등 키(재전송이면 첫 응답) → `expected_state_version` → 규칙.
/// 키를 먼저 보는 이유: 수락된 요청을 다시 보내면 버전이 이미 올라 있어, 버전을 먼저 보면
/// 재전송이 항상 409 가 되어 "첫 응답 반환"이 불가능하기 때문이다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, WorldError> {
    settle_due(state, now.game_time);
    match state.idempotency.lookup(request) {
        Lookup::Replay(first) => return Ok(first),
        Lookup::Conflict => {
            return Err(reject(
                state,
                Rejection::new(
                    ErrorCode::IdempotencyKeyConflict,
                    "같은 멱등 키로 다른 요청이 이미 처리됐다",
                ),
            ));
        }
        Lookup::Miss => {}
    }
    control::ensure_running(state)?;
    if state.battle.is_some() || state.engaging {
        return Err(reject(
            state,
            Rejection::new(
                // 스탯 배분만 전용 코드를 쓴다 (design/33 `IN_BATTLE`).
                if matches!(
                    request.action_id,
                    ActionId::AllocateStat | ActionId::AllocateUnitStat | ActionId::PromoteUnit
                ) {
                    ErrorCode::InBattle
                } else {
                    ErrorCode::InvalidAction
                },
                "전투 중에는 월드 행동을 할 수 없다",
            ),
        ));
    }
    if is_stale(state, request) {
        return Err(reject(
            state,
            Rejection::new(
                ErrorCode::StaleStateVersion,
                "상태가 바뀌었다. 최신 스냅샷을 다시 받아야 한다",
            ),
        ));
    }
    // 흔적을 살피는 동안(게임 20분)에도 이동은 막지 않는다: 이동을 시작하면 조사는 거기서 끝난다 (이미 받은 단서는 남는다).
    // 쉬기는 조사를 마친 뒤에 할 수 있다.
    let investigating = state
        .investigating_until
        .is_some_and(|until| now.game_time < until);
    if investigating && request.action_id == ActionId::Rest {
        return Err(reject(
            state,
            Rejection::new(ErrorCode::InvalidAction, "흔적을 살피는 중이다"),
        ));
    }
    if investigating
        && matches!(
            request.action_id,
            ActionId::MoveToLocation
                | ActionId::MoveToPoint
                | ActionId::ApproachNearby
                | ActionId::ResumeMove
        )
    {
        state.investigating_until = None;
    }
    // 던전 중에는 월드 이동·휴식·조사·사건 기여가 잠긴다 (design/22).
    if dungeon::locks(state, request.action_id) {
        return Err(reject(
            state,
            Rejection::new(ErrorCode::InvalidAction, "던전 안에서는 할 수 없다"),
        ));
    }
    // 사건 기여·휴식은 위치·예약 이동을 건드리지 않고 각자 이벤트가 상태 변경을 확정한다.
    let direct = direct_apply(state, now, request);
    if let Some(result) = direct {
        let accepted = result.map_err(|r| reject(state, r))?;
        let accepted = refresh_after_auto_stop(state, now, accepted);
        state.idempotency.record(request.clone(), accepted.clone());
        return Ok(accepted);
    }
    // 부대를 바꾸는 행동은 먼저 회복분을 확정한다 (새 유닛이 지난 시간만큼 공짜로 회복하지 않게).
    if matches!(
        request.action_id,
        ActionId::EnlistUnit | ActionId::ReleaseUnit | ActionId::ReplaceUnit
    ) {
        recovery::commit(state, now.game_time);
    }
    let change = match request.action_id {
        ActionId::MoveToLocation => moves::move_to(state, now.game_time, request),
        ActionId::MoveToPoint => moves::move_to_point(state, now.game_time, request),
        ActionId::ApproachNearby => moves::approach(state, now.game_time, request),
        ActionId::CancelMove => moves::cancel_move(state, now.game_time),
        ActionId::SetMoveMode => mode::set(state, now.game_time, request),
        ActionId::ResumeMove => resume::action(state, now.game_time),
        ActionId::EnlistUnit => army::enlist(state, request),
        ActionId::ReleaseUnit => army::release_unit(state, request),
        ActionId::ReplaceUnit => army::replace_unit(state, request),
        ActionId::SetTactic => army::set_tactic(state, request),
        ActionId::SetFormation => formation::set(state, request),
        other => Err(Rejection::new(
            ErrorCode::InvalidAction,
            format!("아직 지원하지 않는 행동이다: {other:?}"),
        )),
    }
    .map_err(|rejection| reject(state, rejection))?;
    Ok(commit(state, now, request, change))
}

/// 요청의 상태 버전이 낡았는가. 자동 수련 켜기·끄기는 상태에 대해 멱등이라 버전을 보지 않는다 (서버가 스스로 올리는 버전 때문에 거절하지 않는다).
fn is_stale(state: &WorldState, request: &ActionRequest) -> bool {
    let versioned = !matches!(
        request.action_id,
        ActionId::StartTraining | ActionId::StopTraining
    );
    versioned && request.expected_state_version != state.state_version
}

/// 직접 확정 행동이 자동 수련을 멈추게 했으면(휴식·던전 입장 등) 응답의 버전·후보를 멈춘 뒤 값으로 맞춘다.
fn refresh_after_auto_stop(
    state: &mut WorldState,
    now: ClockReading,
    mut accepted: ActionAccepted,
) -> ActionAccepted {
    if auto_train::enforce(state, now.game_time) {
        accepted.state_version = state.state_version;
        accepted.available_actions = view::available_ids(state, now.game_time);
    }
    accepted
}

/// 이동 변경 경로(`Change`)를 거치지 않고 각자 이벤트로 상태를 확정하는 행동. 해당 없으면 `None`.
fn direct_apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Option<Result<ActionAccepted, Rejection>> {
    match request.action_id {
        ActionId::ContributeEvent => Some(contribute::apply(state, now, request)),
        ActionId::Rest => Some(rest::apply(state, now)),
        action if investigate::handles(action) => Some(investigate::apply(state, now, request)),
        action if bag::handles(action) => Some(bag::apply(state, now, request)),
        action if dungeon::handles(action) => Some(dungeon::apply(state, now, request)),
        action if shop::handles(action) => Some(shop::apply(state, now, request)),
        action if tavern::handles(action) => Some(tavern::apply(state, now, request)),
        action if growth::handles(action) => Some(growth::apply(state, now, request)),
        action if stats::handles(action) => Some(stats::apply(state, now, request)),
        action if unit_stats::handles(action) => Some(unit_stats::apply(state, now, request)),
        action if unit_jobs::handles(action) => Some(unit_jobs::apply(state, now, request)),
        action if unit_skill_order::handles(action) => {
            Some(unit_skill_order::apply(state, now, request))
        }
        action if dialogue::handles(action) => Some(dialogue::apply(state, now, request)),
        action if feed::handles(action) => Some(feed::apply(state, now, request)),
        action if dummy::handles(action) => Some(dummy::apply(state, now, request)),
        action if auto_train::handles(action) => Some(auto_train::apply(state, now, request)),
        action if party::handles(action) => Some(party::apply(state, now, request)),
        _ => None,
    }
}

fn reject(state: &WorldState, rejection: Rejection) -> WorldError {
    WorldError::rejected(rejection.code, rejection.message, state.state_version)
}

/// 변경을 적용한다: 위치, `state_version` + 1, 이벤트, 멱등 기록, 응답.
fn commit(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
    change: Change,
) -> ActionAccepted {
    let continue_after_battle = continue_flag(state, request);
    let accepted = apply_change(state, now, continue_after_battle, change);
    state.idempotency.record(request.clone(), accepted.clone());
    nearby::flush(state, now.game_time);
    accepted
}

/// 변경을 상태에 올린다: 위치, `state_version` + 1, 이벤트, 응답. 요청 없이 시작하는 이동(파티 공동 이동)도 이 길을 쓴다.
pub(super) fn apply_change(
    state: &mut WorldState,
    now: ClockReading,
    continue_after_battle: bool,
    change: Change,
) -> ActionAccepted {
    state.character.position = change.position;
    let roster_changed = change.roster.is_some();
    if let Some(roster) = change.roster {
        state.army = roster.army;
        state.pending = roster.pending;
    }
    if let Some(tactic) = change.tactic {
        state.tactic = tactic;
    }
    if let Some(cells) = change.formation {
        state.formation = cells;
    }
    if roster_changed {
        formation::prune(state);
    }
    // 이동을 시작하면 쉬던 것이 끊긴다 (회복한 만큼 확정하고 `rest_ended`).
    if matches!(
        change.job,
        JobEffect::StartTravel(_) | JobEffect::StartApproach(..)
    ) {
        rest::interrupt(state, now.game_time, RestEndReason::Moved);
    }
    let moves = !matches!(change.job, JobEffect::None);
    match change.job {
        JobEffect::StartTravel(travel) => {
            let resume = ResumeMove::from_travel(&travel, continue_after_battle);
            start_travel(state, now.game_time, travel, None, Some(resume));
        }
        // 개체를 쫓는 이동은 전투 뒤 이어 가지 않는다 (상대가 이미 쓰러졌거나 움직였다).
        JobEffect::StartApproach(travel, roamer) => {
            start_travel(state, now.game_time, travel, Some(roamer), None);
        }
        JobEffect::CancelArrival => halt_travel(state, now.game_time),
        JobEffect::ChangeMode(travel) => mode::apply(state, now.game_time, travel),
        JobEffect::None => {}
    }
    if moves {
        nearby::request(state, true);
    }
    state.state_version = StateVersion(state.state_version.0 + 1);
    state.last_job += 1;
    state.append_event(change.text, change.body);
    for (text, body) in change.after {
        state.append_event(text, body);
    }
    auto_train::enforce(state, now.game_time);
    ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: change.timing.map(|(start, _)| start),
        game_end_seconds: change.timing.map(|(_, end)| end),
        real_duration_seconds: change.timing.map_or(0, |(start, end)| {
            real_seconds(end.seconds_since(start), now)
        }),
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    }
}

/// 진행 중인 이동을 지금 보간 지점에서 접는다: 서술·통계·스태미나를 확정하고 이동 상태와 예약을 지운다. 이동 중이 아니면 아무것도 안 한다.
fn halt_travel(state: &mut WorldState, now: GameTime) {
    let Some(travel) = state.travel.clone() else {
        return;
    };
    travel_log::evaluate(state, now);
    trip_stats::ended(&travel, now, TripEnd::Cancelled);
    stamina::settle(state, now);
    state.travel = None;
    state.resume = None;
    state.approach = None;
    state.jobs.cancel(JobKind::MoveArrival);
    state.jobs.cancel(JobKind::EncounterCheck);
    state.jobs.cancel(JobKind::ModeSwitch);
}

/// 이동을 진행 상태로 올린다: 도착 작업·첫 조우 판정 예약, 접근 대상(있으면)과 이어 갈 이동 기록.
pub(super) fn start_travel(
    state: &mut WorldState,
    now: GameTime,
    travel: Travel,
    approach: Option<RoamerId>,
    resume: Option<ResumeMove>,
) {
    // 이동 중에 받은 새 이동: 이전 이동을 같은 행동 안에서 접는다 (취소 이벤트 없이).
    halt_travel(state, now);
    trip_stats::started(&travel, state.resume.is_some());
    state.resume = resume;
    state.encounter = None;
    state.approach = approach;
    state
        .jobs
        .schedule(travel.arrives_at(), JobKind::MoveArrival);
    state.travel = Some(travel);
    travel_log::begin(state, now);
    encounter::schedule_next_check(state, now);
    mode::schedule_switch(state, now);
}

/// 이동 명령의 `continue_after_battle`: 생략하면 켬. 멈춘 이동을 잇는 `resume_move` 는 처음 정한 값을 이어 쓴다.
fn continue_flag(state: &WorldState, request: &ActionRequest) -> bool {
    let kept = state
        .resume
        .as_ref()
        .filter(|_| request.action_id == ActionId::ResumeMove)
        .map(|resume| resume.continue_after_battle);
    request.continue_after_battle.or(kept).unwrap_or(true)
}

/// 게임 초 → 실제 초 (배속으로 나눠 올림).
fn real_seconds(game_seconds: u64, now: ClockReading) -> u64 {
    (game_seconds as f64 / now.time_scale).ceil() as u64
}
