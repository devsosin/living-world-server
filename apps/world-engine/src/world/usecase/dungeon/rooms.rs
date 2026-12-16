//! 방 진행: 방에 들어서기(종류별 처리), 다음 방 선택, 함정 해제·무시, 휴식 방.

use living_world_domain::character::RunStatus;
use living_world_domain::ids::{ItemId, RoomId};
use living_world_domain::time::GameTime;
use living_world_domain::world::{Dungeon, DungeonLoot, Room, RoomKind};
use living_world_protocol::{
    ActionRequest, ErrorCode, EventBody, ItemSource, RoomId as WireRoomId, RoomKind as WireKind,
    RoomResult, RoomView, TrapChoice,
};
use living_world_rules::dungeon::{
    TrapChoice as RuleChoice, TrapOutcome, choose_room, resolve_room, resolve_trap, roll_loot,
    room_roll, trap_success_chance, use_rest,
};

use super::super::change::Rejection;
use super::super::emit::emit;
use super::super::{effective, investigate, loot};
use super::{current_dungeon, rejection, text};
use crate::world::types::WorldState;

/// 함정 난수의 용도 번호 (보물 굴림과 섞이지 않게).
const TRAP_SALT: u64 = 0x7A;

/// 방에 들어선다: `dungeon_room_entered` 를 남기고 종류별로 처리한다.
/// 보물 방은 들어서는 즉시 정산하고(D-071), 이미 쓴 휴식 방은 그냥 지나간다. 함정·휴식은 행동을 기다리고,
/// 전투·보스 방은 전투를 연다 (`combat`).
pub(super) fn enter_room(state: &mut WorldState, dungeon: &Dungeon, room_id: &RoomId) {
    let Some(room) = dungeon.room(room_id).cloned() else {
        return;
    };
    emit(
        state,
        room.text.clone(),
        EventBody::DungeonRoomEntered {
            room: room_view(&room),
        },
    );
    match room.kind {
        RoomKind::Treasure => {
            let Some(run_id) = run_id(state) else { return };
            let drops = roll_loot(
                &dungeon.reward_table.loot,
                state.world_seed,
                run_id,
                &room.id,
            );
            settle(state, dungeon, &drops, text::looted(), RoomResult::Looted);
        }
        RoomKind::Rest if rest_used(state) => {
            if resolve_room(&mut state.character, dungeon).is_ok() {
                resolved(state, &room.id, text::rest_spent(), RoomResult::Rested);
            }
        }
        RoomKind::Rest | RoomKind::Trap => {}
        RoomKind::Combat | RoomKind::Boss => super::combat::open(state, dungeon, &room),
    }
}

/// `choose_room`: 해결한 방에서 이어진 방으로만 간다 (되돌아갈 수 없다).
pub(super) fn choose(
    state: &mut WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let target = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(방 ID)가 필요하다"))?;
    let dungeon =
        current_dungeon(state).ok_or_else(|| rejection(super::DungeonError::NotInDungeon))?;
    let room = RoomId::new(target);
    // 도주 뒤 같은 방에 다시 맞선다 (D-072): 해결 전 전투·보스 방을 가리키면 전투를 다시 연다.
    if super::view::safe_window(state, now) && super::view::fighting_here(state, &room) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "도망쳐 나온 직후라 아직 다시 맞설 수 없다",
        ));
    }
    if super::view::retry_room(state, now).is_some_and(|id| id == room) {
        if let Some(here) = dungeon.room(&room).cloned() {
            super::combat::open(state, &dungeon, &here);
        }
        return Ok(());
    }
    choose_room(&mut state.character, &dungeon, &room).map_err(rejection)?;
    enter_room(state, &dungeon, &room);
    Ok(())
}

/// `resolve_trap`: 해제 시도(성공률 식)나 무시. 사망 위험은 없다.
pub(super) fn trap(state: &mut WorldState, request: &ActionRequest) -> Result<(), Rejection> {
    let choice = match request.choice {
        Some(TrapChoice::Attempt) => RuleChoice::Attempt,
        Some(TrapChoice::Ignore) => RuleChoice::Ignore,
        None => {
            return Err(Rejection::new(
                ErrorCode::InvalidAction,
                "choice(attempt | ignore)가 필요하다",
            ));
        }
    };
    let dungeon =
        current_dungeon(state).ok_or_else(|| rejection(super::DungeonError::NotInDungeon))?;
    let (room, run_id) = {
        let run = state.character.dungeon_run.as_ref().expect("런이 있다");
        (run.current_room.clone(), run.run_id)
    };
    let here = dungeon.room(&room);
    if here.is_none_or(|r| r.kind != RoomKind::Trap) || run_resolved(state) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "지금 풀 함정이 없다",
        ));
    }
    let evasion = effective::stats(state).evasion;
    let scouting = investigate::mastery(state, investigate::SCOUTING);
    let chance = trap_success_chance(scouting, evasion);
    let roll = room_roll(state.world_seed, run_id, &room, TRAP_SALT);
    let max_hp = effective::stats(state).max_hp;
    let outcome = resolve_trap(choice, chance, roll, state.character.hp, max_hp);
    resolve_room(&mut state.character, &dungeon).map_err(rejection)?;
    match outcome {
        TrapOutcome::Disarmed => {
            // 소량의 보상: 보물 굴림을 한 번만 돈다.
            let small = DungeonLoot {
                rolls: 1,
                ..dungeon.reward_table.loot.clone()
            };
            let drops = roll_loot(&small, state.world_seed, run_id, &room);
            settle(
                state,
                &dungeon,
                &drops,
                text::trap_disarmed(),
                RoomResult::TrapDisarmed,
            );
        }
        TrapOutcome::Failed { damage } => {
            state.character.hp = state.character.hp.saturating_sub(damage).max(1);
            resolved(
                state,
                &room,
                text::trap_failed(damage),
                RoomResult::TrapFailed,
            );
        }
        TrapOutcome::Ignored => {
            resolved(state, &room, text::trap_ignored(), RoomResult::TrapIgnored);
        }
    }
    Ok(())
}

/// `use_rest_room`: 런당 1회 HP·MP 를 최대치의 50% 회복한다.
pub(super) fn rest(state: &mut WorldState) -> Result<(), Rejection> {
    let dungeon =
        current_dungeon(state).ok_or_else(|| rejection(super::DungeonError::NotInDungeon))?;
    let room = state
        .character
        .dungeon_run
        .as_ref()
        .map(|run| run.current_room.clone())
        .expect("런이 있다");
    let max = effective::stats(state);
    let (hp, mp) =
        use_rest(&mut state.character, &dungeon, max.max_hp, max.max_mp).map_err(rejection)?;
    resolved(state, &room, text::rested(hp, mp), RoomResult::Rested);
    Ok(())
}

/// 방 해결을 알린다 (`dungeon_room_resolved`). 규칙은 이미 해결로 기록했다.
pub(super) fn resolved(state: &mut WorldState, room: &RoomId, text: String, result: RoomResult) {
    emit(
        state,
        text,
        EventBody::DungeonRoomResolved {
            room: WireRoomId::new(room.0.clone()),
            result,
        },
    );
}

/// 드롭을 정산하고 방 해결을 알린다. 가방이 가득하면 보류된다 (한 번의 정산).
fn settle(
    state: &mut WorldState,
    dungeon: &Dungeon,
    drops: &[(ItemId, u32)],
    text: String,
    result: RoomResult,
) {
    let Some(room) = state
        .character
        .dungeon_run
        .as_ref()
        .map(|run| run.current_room.clone())
    else {
        return;
    };
    // 보물 방은 여기서 처음 해결로 기록한다 (함정은 호출 전에 이미 기록했다).
    if !run_resolved(state) {
        let _ = resolve_room(&mut state.character, dungeon);
    }
    super::note(state, 0, 0, drops);
    loot::settle_drops(state, drops, ItemSource::DungeonRoom);
    resolved(state, &room, text, result);
}

fn run_id(state: &WorldState) -> Option<u64> {
    state.character.dungeon_run.as_ref().map(|run| run.run_id)
}

fn run_resolved(state: &WorldState) -> bool {
    state
        .character
        .dungeon_run
        .as_ref()
        .is_some_and(|run| run.room_resolved)
}

fn rest_used(state: &WorldState) -> bool {
    state
        .character
        .dungeon_run
        .as_ref()
        .is_some_and(|run| run.rest_used && run.status == RunStatus::Active)
}

/// 방의 와이어 모양.
pub(super) fn room_view(room: &Room) -> RoomView {
    RoomView {
        id: WireRoomId::new(room.id.0.clone()),
        kind: wire_kind(room.kind),
        text: room.text.clone(),
    }
}

/// 방 종류의 와이어 값.
pub(super) fn wire_kind(kind: RoomKind) -> WireKind {
    match kind {
        RoomKind::Combat => WireKind::Combat,
        RoomKind::Treasure => WireKind::Treasure,
        RoomKind::Trap => WireKind::Trap,
        RoomKind::Rest => WireKind::Rest,
        RoomKind::Boss => WireKind::Boss,
    }
}
