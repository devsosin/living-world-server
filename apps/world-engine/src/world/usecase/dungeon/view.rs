//! 던전 스냅샷과 가능한 행동.

use living_world_domain::ids::RoomId;
use living_world_domain::time::GameTime;
use living_world_domain::world::{Dungeon, RoomKind};
use living_world_protocol::{
    ActionId, DungeonEntrance, DungeonId as WireDungeonId, DungeonStatus, DungeonView, RoomChoice,
    RoomId as WireRoomId, RoomKind as WireKind,
};
use living_world_rules::dungeon::previews;

use super::rooms::{room_view, wire_kind};
use super::{at_entrance, current_dungeon, text};
use crate::world::types::WorldState;
use crate::world::usecase::investigate;

/// 지금 요청할 수 있는 던전 행동.
/// 런 중이면 현재 방에 맞는 것과 포기, 아니면 서 있는 입구의 던전이 있을 때 입장.
pub(in crate::world::usecase) fn available(state: &WorldState, now: GameTime) -> Vec<ActionId> {
    let Some(dungeon) = current_dungeon(state) else {
        return if !entrances(state, now).is_empty() {
            vec![ActionId::EnterDungeon]
        } else {
            Vec::new()
        };
    };
    let Some(run) = &state.character.dungeon_run else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    let kind = dungeon.room(&run.current_room).map(|room| room.kind);
    if run.room_resolved {
        if !dungeon.next_rooms(&run.current_room).is_empty() {
            ids.push(ActionId::ChooseRoom);
        }
    } else if retry_room(state, now).is_some() {
        ids.push(ActionId::ChooseRoom);
    } else {
        match kind {
            Some(RoomKind::Trap) => ids.push(ActionId::ResolveTrap),
            Some(RoomKind::Rest) if !run.rest_used => ids.push(ActionId::UseRestRoom),
            _ => {}
        }
    }
    ids.push(ActionId::LeaveDungeon);
    ids
}

/// 스냅샷 `dungeon`: 런 중일 때만.
pub(in crate::world::usecase) fn snapshot(
    state: &WorldState,
    now: GameTime,
) -> Option<DungeonView> {
    let dungeon = current_dungeon(state)?;
    let run = state.character.dungeon_run.as_ref()?;
    let room = dungeon.room(&run.current_room)?;
    let scouting = investigate::mastery(state, investigate::SCOUTING);
    let mut next_choices: Vec<RoomChoice> = previews(&dungeon, run, scouting)
        .into_iter()
        .enumerate()
        .map(|(index, preview)| {
            let kind = preview.kind.map_or(WireKind::Unknown, wire_kind);
            RoomChoice {
                room_id: WireRoomId::new(preview.room.0),
                kind,
                label: text::path_label(index, kind_hint(kind)),
            }
        })
        .collect();
    // 도주 뒤에는 같은 방에 다시 맞서는 선택지 하나가 있다 (D-072).
    if let Some(id) = retry_room(state, now) {
        next_choices.push(RoomChoice {
            room_id: WireRoomId::new(id.0),
            kind: wire_kind(room.kind),
            label: text::retry_label(),
        });
    }
    Some(DungeonView {
        dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
        name: dungeon.name.clone(),
        status: DungeonStatus::Active,
        current_room: room_view(room),
        next_choices,
        cleared_rooms: run
            .cleared_rooms
            .iter()
            .map(|id| WireRoomId::new(id.0.clone()))
            .collect(),
        rest_used: run.rest_used,
        retry_after_seconds: run.retry_after.filter(|until| now < *until),
    })
}

/// 스냅샷 `dungeon_entrances`: 발견한 입구에 서 있을 때만 그 던전 (런 중에는 비운다).
pub(in crate::world::usecase) fn entrances(
    state: &WorldState,
    now: GameTime,
) -> Vec<DungeonEntrance> {
    if state.character.dungeon_run.is_some() {
        return Vec::new();
    }
    state
        .catalog
        .dungeons
        .iter()
        .filter(|dungeon| at_entrance_view(state, now, dungeon))
        .map(|dungeon| DungeonEntrance {
            dungeon_id: WireDungeonId::new(dungeon.id.0.clone()),
            name: dungeon.name.clone(),
            recommended_level: dungeon.recommended_level,
            cooldown_until_seconds: state
                .character
                .dungeon_cooldowns
                .iter()
                .find(|c| c.dungeon == dungeon.id && now < c.until)
                .map(|c| c.until),
        })
        .collect()
}

/// 입구 위치 판정 (이동 중에는 보이지 않는다).
fn at_entrance_view(state: &WorldState, now: GameTime, dungeon: &Dungeon) -> bool {
    at_entrance(state, now, dungeon)
}

/// 종류를 아는 방은 이름으로, 모르는 방은 기척으로 말한다 (모르는 방의 종류를 새지 않는다).
fn kind_hint(kind: WireKind) -> &'static str {
    match kind {
        WireKind::Combat => "싸움의 기척",
        WireKind::Treasure => "무언가 놓여 있다",
        WireKind::Trap => "함정의 낌새",
        WireKind::Rest => "쉴 만한 자리",
        WireKind::Boss => "압도적인 기운",
        WireKind::Unknown => "희미한 기척",
    }
}

/// 도주·무승부 뒤 안전 시간 안인가: 이 동안은 같은 방에 다시 맞설 수 없다 (D-101).
pub(super) fn safe_window(state: &WorldState, now: GameTime) -> bool {
    state
        .character
        .dungeon_run
        .as_ref()
        .and_then(|run| run.retry_after)
        .is_some_and(|until| now < until)
}

/// 도주 등으로 전투가 닫힌 해결 전 전투·보스 방: 다시 맞설 수 있다.
pub(super) fn retry_room(state: &WorldState, now: GameTime) -> Option<RoomId> {
    let dungeon = current_dungeon(state)?;
    let run = state.character.dungeon_run.as_ref()?;
    let room = dungeon.room(&run.current_room)?;
    let fights = matches!(room.kind, RoomKind::Combat | RoomKind::Boss);
    (fights
        && !run.room_resolved
        && state.battle.is_none()
        && !state.engaging
        && !safe_window(state, now))
    .then(|| run.current_room.clone())
}

/// 이 방이 지금 해결 전인 현재 전투·보스 방인가 (안전 시간 안의 재도전 요청을 가려낸다).
pub(super) fn fighting_here(state: &WorldState, room: &RoomId) -> bool {
    let (Some(dungeon), Some(run)) = (current_dungeon(state), state.character.dungeon_run.as_ref())
    else {
        return false;
    };
    &run.current_room == room
        && !run.room_resolved
        && dungeon
            .room(room)
            .is_some_and(|room| matches!(room.kind, RoomKind::Combat | RoomKind::Boss))
}
