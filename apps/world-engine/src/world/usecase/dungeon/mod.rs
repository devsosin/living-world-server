//! 던전 런 (design/22, D-030): `enter_dungeon`·`choose_room`·`resolve_trap`·`use_rest_room`·`leave_dungeon`,
//! 스냅샷 `dungeon`. 런은 캐릭터 상태(`dungeon_run`)에 저장돼 재접속·재시작 뒤에도 이어진다.
//! 방 진행은 게임 시간을 쓰지 않고(즉시), 런 중에는 월드 이동·휴식·거래·조사가 잠긴다.
//! 한 행동이 낳는 이벤트는 모두 한 번의 액터 작업 안에서 확정한다 (멱등 키는 `act` 가 막는다).

mod combat;
mod rooms;
mod text;
mod view;

use living_world_domain::character::{DungeonRun, RunStatus};
use living_world_domain::ids::{DungeonId, ItemId};
use living_world_domain::item::ItemStack;
use living_world_domain::time::GameTime;
use living_world_domain::world::Dungeon;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, DungeonId as WireDungeonId,
    DungeonSummary, ErrorCode, EventBody, ItemSource, RestEndReason, SkillChange,
};
use living_world_rules::dungeon::{DungeonError, ENTRANCE_RANGE_KM, end_run, enter, leave};

use super::change::Rejection;
use super::emit::emit;
use super::{discover, loot, nearby, recovery, rest, view as action_view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

pub(super) use combat::after_battle;
pub(in crate::world::usecase) use combat::{BossRoom, DungeonFoe, boss_room, foes};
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
    if let Some(run) = state.character.dungeon_run.as_mut() {
        run.mastery_at_entry = state
            .character
            .skill_progress
            .iter()
            .map(|progress| (progress.skill.clone(), progress.mastery()))
            .collect();
    }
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
                | ActionId::AllocateUnitStat
                | ActionId::PromoteUnit
        )
}

/// 런에 받은 것을 더한다 (클리어·패배 요약, D-070).
pub(super) fn note(state: &mut WorldState, exp: u64, gold: u64, items: &[(ItemId, u32)]) {
    let Some(run) = state.character.dungeon_run.as_mut() else {
        return;
    };
    run.exp_gained += exp;
    run.gold_gained += gold;
    for (item, count) in items {
        match run
            .items_gained
            .iter_mut()
            .find(|stack| &stack.item == item)
        {
            Some(stack) => stack.count += count,
            None => run.items_gained.push(ItemStack {
                item: item.clone(),
                count: *count,
            }),
        }
    }
}

/// 보스를 쓰러뜨렸다: 확정 장비를 주고 런을 마치며 쿨다운을 시작한다 (`dungeon_cleared`).
pub(super) fn clear(state: &mut WorldState, dungeon: &Dungeon, now: GameTime) {
    let rewards = &dungeon.reward_table;
    // 보스 경험치는 보스 방 전투 보상 총량에 이미 들어가 분배됐다(`outcome::reward`). 여기서는 장비만 준다.
    let boss_item = [(rewards.boss_item.clone(), 1)];
    loot::settle_drops(state, &boss_item, ItemSource::DungeonRoom);
    note(state, 0, 0, &boss_item);
    let Ok(run) = end_run(&mut state.character, dungeon, RunStatus::Cleared, now) else {
        return;
    };
    let cooldown = GameTime(now.0 + dungeon.cooldown_game_seconds);
    let summary = summary(state, &run, Some(cooldown));
    emit(
        state,
        text::cleared(&state.character.name, &dungeon.name),
        EventBody::DungeonCleared {
            dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
            rewards: boss_item
                .iter()
                .map(|(item, count)| ItemStack {
                    item: item.clone(),
                    count: *count,
                })
                .collect(),
            summary: Some(summary),
        },
    );
}

/// 던전 전투에서 쓰러졌다: 런이 `failed` 로 끝난다 (쿨다운 없음, 받은 보상 유지). 후송은 패배 처리가 이미 했다.
pub(super) fn fail(state: &mut WorldState, dungeon: &Dungeon, now: GameTime) {
    let Ok(run) = end_run(&mut state.character, dungeon, RunStatus::Failed, now) else {
        return;
    };
    let summary = summary(state, &run, None);
    emit(
        state,
        text::failed(&dungeon.name),
        EventBody::DungeonFailed {
            dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
            summary: Some(summary),
        },
    );
}

/// 끝난 런의 요약: 해결한 방 수, 받은 것, 런 동안 오른 숙련.
fn summary(state: &WorldState, run: &DungeonRun, cooldown: Option<GameTime>) -> DungeonSummary {
    let skill_changes = state
        .character
        .skill_progress
        .iter()
        .filter_map(|progress| {
            let from = run
                .mastery_at_entry
                .iter()
                .find(|(skill, _)| skill == &progress.skill)
                .map_or(0, |(_, level)| *level);
            let to = progress.mastery();
            (to > from).then(|| SkillChange {
                skill: progress.skill.clone(),
                from,
                to,
            })
        })
        .collect();
    DungeonSummary {
        rooms_cleared: u32::try_from(run.cleared_rooms.len()).unwrap_or(u32::MAX),
        exp: run.exp_gained,
        gold: run.gold_gained,
        items: run.items_gained.clone(),
        skill_changes,
        cooldown_until_seconds: cooldown,
    }
}
