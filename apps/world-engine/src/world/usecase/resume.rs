//! 전투 뒤 이동 계속 (SRV-62): 전투로 끊긴 이동(`state.resume`)을 이어 가거나 그 자리에서 멈춰 선택지를 준다.
//! 판정은 `rules::movement::after_battle` 이 하고, 여기서는 새 이동을 시작하고 이벤트·서술을 남긴다.
//! 조우 규칙과 쿨다운은 전투 종료가 이미 정한 대로 둔다.

use living_world_domain::time::GameTime;
use living_world_protocol::{BattleResult, ErrorCode, EventBody, MoveMode, PausedMove};
use living_world_rules::movement::{
    AfterBattle, Ending, MoveError, MovementMode, PauseReason, ResumeMove, Travel, after_battle,
    cooldown_until, is_low_hp, plan_free_move, plan_move,
};
use living_world_rules::state::Engagement;

use super::act::start_travel;
use super::change::{Change, Rejection};
use super::emit::emit;
use super::{effective, moves, nearby, recovery, stamina};
use crate::world::types::WorldState;

/// `resume_move`: 멈춰 선택을 기다리는 이동을 이어 간다. 멈춘 이동이 없으면 `INVALID_ACTION`.
pub(super) fn action(state: &WorldState, now: GameTime) -> Result<Change, Rejection> {
    let resume = state
        .resume
        .as_ref()
        .filter(|resume| resume.paused.is_some())
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "이어 갈 멈춘 이동이 없다"))?;
    let travel = plan(state, now, resume)
        .map_err(|error| Rejection::new(ErrorCode::from(&error), error.to_string()))?;
    Ok(moves::started(state, travel))
}

/// 지금 `resume_move` 를 요청할 수 있는가: 멈춘 이동이 있고 서 있다.
pub(super) fn available(state: &WorldState, now: GameTime) -> bool {
    state.travel.is_none()
        && state
            .resume
            .as_ref()
            .is_some_and(|resume| resume.paused.is_some())
        && action(state, now).is_ok()
}

/// 스냅샷 `paused_move`.
pub(super) fn paused_view(state: &WorldState) -> Option<PausedMove> {
    let resume = state.resume.as_ref()?;
    Some(PausedMove {
        reason: resume.paused?,
        destination: resume.destination.clone(),
        target: resume.target,
        mode: MoveMode::from(resume.mode),
    })
}

/// 전투가 끝났다 (HP 는 이미 반영됐다): 끊긴 이동이 있으면 이어 가거나 멈춘다.
/// `continue_after_battle` 이 꺼져 있으면 예전처럼 그냥 멈춘다 (선택지도 없다).
pub(super) fn after(state: &mut WorldState, now: GameTime, result: &BattleResult) {
    let Some(resume) = state.resume.clone() else {
        return;
    };
    if !resume.continue_after_battle {
        state.resume = None;
        return;
    }
    let max_hp = effective::stats(state).max_hp;
    match after_battle(ending(result), state.character.hp, max_hp) {
        AfterBattle::Resume => continue_move(state, now, &resume),
        AfterBattle::Pause(reason) => pause(state, resume, reason),
    }
}

fn ending(result: &BattleResult) -> Ending {
    match result {
        BattleResult::Victory { .. } => Ending::Victory,
        BattleResult::Defeat { .. } => Ending::Defeat,
        BattleResult::Fled => Ending::Fled,
        BattleResult::Draw => Ending::Draw,
    }
}

/// 같은 이동을 다시 시작한다. 계획이 서지 않으면(이미 도착 지점 등) 멈춘다.
fn continue_move(state: &mut WorldState, now: GameTime, resume: &ResumeMove) {
    let Ok(travel) = plan(state, now, resume) else {
        state.resume = None;
        return;
    };
    let mut change = moves::started(state, travel.clone());
    if let EventBody::MoveStarted { resumed, .. } = &mut change.body {
        *resumed = true;
    }
    state.character.position = change.position;
    start_travel(state, now, travel, None, Some(resume.clone()));
    nearby::request(state, true);
    emit(state, change.text, change.body);
}

/// 이동 중 접촉 전에 멈출 때다 (D-024): HP 가 아주 낮고 이동을 이어 갈 수 있으면 접촉 대신 `low_hp` 로 멈춘다.
/// 멈추면 조우 쿨다운을 걸고(도주와 같다) `true`. 이어 갈 이동이 없거나 꺼져 있으면 `false` (예전처럼 전투).
pub(super) fn pause_before_contact(state: &mut WorldState, at: GameTime) -> bool {
    let vitals = recovery::current(state, at);
    if !is_low_hp(vitals.hp, vitals.max_hp) {
        return false;
    }
    let Some(resume) = state
        .resume
        .clone()
        .filter(|resume| resume.continue_after_battle)
    else {
        return false;
    };
    recovery::commit(state, at);
    state.encounter_cooldown_until = Some(cooldown_until(at));
    pause(state, resume, PauseReason::LowHp);
    true
}

fn pause(state: &mut WorldState, mut resume: ResumeMove, reason: PauseReason) {
    resume.paused = Some(reason);
    let body = EventBody::MovePaused {
        reason,
        destination: resume.destination.clone(),
        target: resume.target,
    };
    state.resume = Some(resume);
    // 멈춤 안내는 로그 줄을 남기지 않는다 (빈 `text`, 상태·이벤트는 그대로).
    emit(state, String::new(), body);
}

/// 지금 자리에서 `resume` 의 목적지로 가는 이동을 계획한다: 노선 이동이었으면 노선으로, 안 되면(후송 등)
/// 목적지 좌표로 길을 찾는다. 수단은 끊긴 때의 것이고, 스태미나가 모자라면 걷기로 간다.
fn plan(state: &WorldState, now: GameTime, resume: &ResumeMove) -> Result<Travel, MoveError> {
    let character = stamina::character_at(state, now);
    if let Some(destination) = &resume.destination
        && resume.route.is_some()
        && let Ok(travel) = plan_move(&state.map, &character, Engagement::Free, destination, now)
    {
        return Ok(travel);
    }
    plan_free_move(
        &state.map,
        &character,
        Engagement::Free,
        resume.target,
        resume.mode,
        now,
    )
    .or_else(|_| {
        plan_free_move(
            &state.map,
            &character,
            Engagement::Free,
            resume.target,
            MovementMode::Walk,
            now,
        )
    })
}
