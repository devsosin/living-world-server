//! 던전 전투 방·보스 (design/22, D-069): 방의 고정 구성으로 전투를 열고, 끝난 결과를 런에 반영한다.
//! 레벨·보상은 D-054 깊이 단계(입구 좌표에서 파생)를 쓰고 보스 방의 첫 몬스터는 우두머리다. 마릿수는 늘리지 않는다.

use living_world_domain::EntityId;
use living_world_domain::ids::{DungeonId, ItemId};
use living_world_domain::monster::MonsterSpecies;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_domain::world::{Dungeon, Room, RoomKind};
use living_world_protocol::{
    BattleResult, Encounter, EncounterSource, EventBody, RoomId as WireRoomId, RoomResult,
};
use living_world_rules::dungeon::{FLEE_SAFE_MINUTES, resolve_room};
use living_world_rules::encounter::{DepthTier, depth_at};

use super::super::emit::emit;
use super::super::engage;
use super::{clear, current_dungeon, fail, note, rooms, text};
use crate::world::types::WorldState;

/// 전투 방의 적 한 마리 (구성 순서대로, 보스 방이면 첫 마리가 보스).
pub(in crate::world::usecase) struct DungeonFoe {
    pub species: MonsterSpecies,
    pub tier: DepthTier,
    pub level: u32,
    pub leader: bool,
}

/// 지금 열린(해결 전) 보스 방의 보스 풀 정보 (D-093).
pub(in crate::world::usecase) struct BossRoom {
    pub dungeon: DungeonId,
    /// `reward_table.boss_exp`: 보스 처치 경험치와 합쳐 보스 풀 기본값이 된다.
    pub exp: u64,
}

/// 지금 열린(해결 전) 보스 방이면 그 정보. 아니면 `None`. 보스 경험치는 일반 풀과 따로 정산한다.
pub(in crate::world::usecase) fn boss_room(state: &WorldState) -> Option<BossRoom> {
    let dungeon = current_dungeon(state)?;
    let run = state.character.dungeon_run.as_ref()?;
    let open_boss_room = !run.room_resolved
        && dungeon
            .room(&run.current_room)
            .is_some_and(|room| room.kind == RoomKind::Boss);
    open_boss_room.then(|| BossRoom {
        dungeon: dungeon.id.clone(),
        exp: dungeon.reward_table.boss_exp,
    })
}

/// 지금 열린(해결 전) 전투·보스 방의 적 구성. 전투 방이 아니면 `None`.
pub(in crate::world::usecase) fn foes(state: &WorldState) -> Option<Vec<DungeonFoe>> {
    let dungeon = current_dungeon(state)?;
    let run = state.character.dungeon_run.as_ref()?;
    if run.room_resolved {
        return None;
    }
    let room = dungeon.room(&run.current_room)?;
    if !matches!(room.kind, RoomKind::Combat | RoomKind::Boss) {
        return None;
    }
    let tier = depth_tier(state, &dungeon);
    let boss = room.kind == RoomKind::Boss;
    room.monsters
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let species = state.catalog.species(id)?.clone();
            Some(DungeonFoe {
                level: foe_level(&species, &dungeon, tier, state.character.level),
                species,
                tier,
                leader: boss && index == 0,
            })
        })
        .collect()
}

/// 전투·보스 방을 연다: 조우(`source: dungeon`)를 기록하고 전투 시작을 요청한다.
/// 재도전(도주 뒤 `choose_room`)도 같은 길이다.
pub(super) fn open(state: &mut WorldState, _dungeon: &Dungeon, room: &Room) {
    let Some(foes) = foes(state) else {
        return;
    };
    let Some(first) = foes.first() else {
        return;
    };
    let count = u32::try_from(foes.len()).unwrap_or(u32::MAX);
    let boss = room.kind == RoomKind::Boss;
    let encounter = Encounter {
        id: EntityId(state.last_entity + 1),
        species: first.species.id.clone(),
        name: group_name(&foes, boss),
        tameable: false,
        count,
        depth: first.tier.index(),
        level: first.level,
    };
    state.last_entity += u64::from(count);
    state.encounter = Some(encounter.clone());
    emit(
        state,
        text::foe_ahead(&first.species.name),
        EventBody::EncounterStarted {
            encounter,
            source: Some(EncounterSource::Dungeon),
            roamer_id: None,
            dungeon_room: Some(WireRoomId::new(room.id.0.clone())),
            npc: false,
            position: None,
            point: None,
        },
    );
    engage::request(state);
}

/// 전투가 끝났다: 던전 전투 방이었다면 결과를 런에 반영한다.
/// 승리는 방 해결(보스면 클리어), 패배는 런 실패, 도주·무승부는 방을 해결 전 그대로 두어 재도전하게 한다.
pub(in crate::world::usecase) fn after_battle(
    state: &mut WorldState,
    now: GameTime,
    result: &BattleResult,
    share: Option<u64>,
) {
    if foes(state).is_none() {
        return;
    }
    let Some(dungeon) = current_dungeon(state) else {
        return;
    };
    match result {
        BattleResult::Victory { gold, drops, .. } => {
            let items = merge(drops);
            note(state, share.unwrap_or(0), u64::from(*gold), &items);
            win(state, &dungeon, now);
        }
        BattleResult::Defeat { .. } => fail(state, &dungeon, now),
        // 도주·무승부: 방은 해결 전 그대로이고, 안전 시간 동안은 다시 맞설 수 없다 (D-101).
        BattleResult::Fled | BattleResult::Draw => {
            if let Some(run) = state.character.dungeon_run.as_mut() {
                run.retry_after = Some(GameTime(now.0 + FLEE_SAFE_MINUTES * SECONDS_PER_MINUTE));
            }
        }
    }
}

fn win(state: &mut WorldState, dungeon: &Dungeon, now: GameTime) {
    let Ok(outcome) = resolve_room(&mut state.character, dungeon) else {
        return;
    };
    let Some(room) = state
        .character
        .dungeon_run
        .as_ref()
        .map(|run| run.current_room.clone())
    else {
        return;
    };
    rooms::resolved(state, &room, text::room_won(), RoomResult::Won);
    if outcome.cleared {
        clear(state, dungeon, now);
    }
}

/// 같은 아이템을 합친다 (처음 나온 순서 유지).
fn merge(drops: &[ItemId]) -> Vec<(ItemId, u32)> {
    let mut stacks: Vec<(ItemId, u32)> = Vec::new();
    for item in drops {
        match stacks.iter_mut().find(|(known, _)| known == item) {
            Some((_, count)) => *count += 1,
            None => stacks.push((item.clone(), 1)),
        }
    }
    stacks
}

/// 던전의 깊이 단계: 입구 좌표에서 파생한다 (D-054).
fn depth_tier(state: &WorldState, dungeon: &Dungeon) -> DepthTier {
    state
        .catalog
        .hidden_locations
        .iter()
        .find(|hidden| hidden.id == dungeon.entrance)
        .map_or(DepthTier::Edge, |hidden| depth_at(&state.map, hidden.point))
}

/// 적 레벨: 성장표가 있는 종은 `권장 레벨 + 깊이 가산`, 플레이어 레벨(최소 1)이 상한이다 (D-054 와 같은 상한).
fn foe_level(species: &MonsterSpecies, dungeon: &Dungeon, tier: DepthTier, player: u32) -> u32 {
    if species.growth.is_none() {
        return 1;
    }
    (dungeon.recommended_level + tier.level_bonus())
        .min(player.max(1))
        .max(1)
}

/// 조우 이름 (전투 요약 문장이 쓴다).
fn group_name(foes: &[DungeonFoe], boss: bool) -> String {
    let first = &foes[0].species.name;
    let same = foes.iter().all(|foe| foe.species.id == foes[0].species.id);
    let count = foes.len();
    let lead = if boss { "우두머리 " } else { "" };
    match (count, same) {
        (1, _) => format!("{lead}{first}"),
        (_, true) => format!("{lead}{first} {count}마리"),
        _ => format!("{lead}{first} 외 {}마리", count - 1),
    }
}
