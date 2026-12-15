//! 던전 런 (design/22, D-030): `enter_dungeon`·`choose_room`·`resolve_trap`·`use_rest_room`·`leave_dungeon`,
//! 스냅샷 `dungeon`. 런은 캐릭터 상태(`dungeon_run`)에 저장돼 재접속·재시작 뒤에도 이어진다.
//! 방 진행은 게임 시간을 쓰지 않고(즉시), 런 중에는 월드 이동·휴식·거래·조사가 잠긴다.
//! 한 행동이 낳는 이벤트는 모두 한 번의 액터 작업 안에서 확정한다 (멱등 키는 `act` 가 막는다).

mod combat;
mod rooms;
mod text;
mod view;

use living_world_domain::ids::DungeonId;
use living_world_domain::time::GameTime;
use living_world_domain::world::Dungeon;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, DungeonId as WireDungeonId, ErrorCode,
    EventBody, RestEndReason,
};
use living_world_rules::dungeon::{DungeonError, ENTRANCE_RANGE_KM, enter, leave};

use super::change::Rejection;
use super::emit::emit;
use super::{discover, nearby, recovery, rest, view as action_view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

pub(super) use view::{available, entrances, snapshot};

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::EnterDungeon
            | ActionId::ChooseRoom
            | ActionId::ResolveTrap
            | ActionId::UseRestRoom
            | ActionId::LeaveDungeon
    )
}

/// 던전 런 중인가 (월드 이동·휴식·거래·조사를 잠그는 기준).
pub(super) fn in_run(state: &WorldState) -> bool {
    state.character.dungeon_run.is_some()
}

/// 던전 행동 하나를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    recovery::commit(state, now.game_time);
    match request.action_id {
        ActionId::EnterDungeon => enter_dungeon(state, now.game_time, request)?,
        ActionId::ChooseRoom => rooms::choose(state, now.game_time, request)?,
        ActionId::ResolveTrap => rooms::trap(state, request)?,
        ActionId::UseRestRoom => rooms::rest(state)?,
        _ => leave_dungeon(state, now.game_time)?,
    }
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: action_view::available_ids(state, now.game_time),
    })
}

/// 입장: 입구에 서 있고(이동·휴식·조사 중이 아님) 쿨다운이 아니면 입구 방에서 시작한다.
fn enter_dungeon(
    state: &mut WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let id = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(던전 ID)가 필요하다"))?;
    let dungeon = state
        .catalog
        .dungeons
        .iter()
        .find(|dungeon| dungeon.id.0 == id)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "알 수 없는 던전이다"))?;
    if in_run(state) {
        return Err(rejection(DungeonError::AlreadyInDungeon));
    }
    if state.travel.is_some() {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "이동 중에는 던전에 들어갈 수 없다",
        ));
    }
    if state.investigating_until.is_some_and(|until| now < until) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "흔적을 살피는 중이다",
        ));
    }
    let at_entrance = at_entrance(state, now, &dungeon);
    let run_id = state.last_run + 1;
    enter(&mut state.character, &dungeon, run_id, at_entrance, now).map_err(rejection)?;
    state.last_run = run_id;
    // 쉬던 것은 끊긴다 (회복한 만큼은 이미 확정했다).
    rest::interrupt(state, now, RestEndReason::Moved);
    emit(
        state,
        text::entered(&dungeon.name),
        EventBody::DungeonEntered {
            dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
            name: dungeon.name.clone(),
        },
    );
    let entrance = dungeon.entrance_room().id.clone();
    rooms::enter_room(state, &dungeon, &entrance);
    nearby::request(state, true);
    Ok(())
}

/// 포기: 쿨다운 없이 런을 끝낸다. 받은 방 보상은 유지된다.
fn leave_dungeon(state: &mut WorldState, now: GameTime) -> Result<(), Rejection> {
    let dungeon = current_dungeon(state).ok_or_else(|| rejection(DungeonError::NotInDungeon))?;
    leave(&mut state.character, &dungeon, now).map_err(rejection)?;
    emit(
        state,
        text::left(&dungeon.name),
        EventBody::DungeonLeft {
            dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
        },
    );
    nearby::request(state, true);
    Ok(())
}

/// 지금 런의 던전 정의.
pub(super) fn current_dungeon(state: &WorldState) -> Option<Dungeon> {
    let id: &DungeonId = &state.character.dungeon_run.as_ref()?.dungeon;
    state
        .catalog
        .dungeons
        .iter()
        .find(|dungeon| &dungeon.id == id)
        .cloned()
}

/// 발견한 입구에서 `ENTRANCE_RANGE_KM` 안에 정지해 서 있는가.
pub(super) fn at_entrance(state: &WorldState, now: GameTime, dungeon: &Dungeon) -> bool {
    let (Some(entrance), Some(here)) = (
        discover::discovered_point(state, &dungeon.entrance),
        nearby::character_point(state, now),
    ) else {
        return false;
    };
    state.travel.is_none() && entrance.distance(here) <= ENTRANCE_RANGE_KM
}

/// 규칙 거절 → 계약 오류 코드 (design/15).
pub(super) fn rejection(error: DungeonError) -> Rejection {
    let code = match error {
        DungeonError::Cooldown { .. } => ErrorCode::DungeonCooldown,
        DungeonError::AlreadyInDungeon => ErrorCode::AlreadyInDungeon,
        DungeonError::NotInDungeon => ErrorCode::NotInDungeon,
        DungeonError::RoomNotAvailable | DungeonError::RoomNotResolved => {
            ErrorCode::RoomNotAvailable
        }
        DungeonError::NotAtEntrance | DungeonError::RestUnavailable => ErrorCode::InvalidAction,
    };
    Rejection::new(code, error.to_string())
}

/// 던전 런 중에 잠기는 월드 행동인가 (이동·휴식·조사·사건 기여).
pub(super) fn locks(state: &WorldState, action: ActionId) -> bool {
    in_run(state)
        && matches!(
            action,
            ActionId::MoveToLocation
                | ActionId::MoveToPoint
                | ActionId::CancelMove
                | ActionId::ApproachNearby
                | ActionId::ResumeMove
                | ActionId::SetMoveMode
                | ActionId::Rest
                | ActionId::InvestigateSign
                | ActionId::ContributeEvent
        )
}
