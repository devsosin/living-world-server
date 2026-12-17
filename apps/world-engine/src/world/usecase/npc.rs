//! 주요 NPC (design/08·21): 스냅샷 `npcs_here` 와 대화를 걸 수 있는 조건. 대화 진행은 `dialogue` 가 맡는다.

use living_world_domain::ids::LocationId;
use living_world_domain::time::Position;
use living_world_protocol::NpcHere;

use super::affinity;
use crate::world::types::WorldState;

/// 캐릭터가 NPC 가 있을 수 있는 장소에 정지해 있으면 그 장소 (이동 중이거나 던전 중이면 없다).
pub(super) fn place(state: &WorldState) -> Option<&LocationId> {
    if state.travel.is_some() || state.character.dungeon_run.is_some() {
        return None;
    }
    match &state.character.position {
        Position::AtNode { location } => Some(location),
        _ => None,
    }
}

/// 말을 걸 수 있는 상황인가: 전투·조우 중이 아니다.
pub(super) fn can_talk(state: &WorldState) -> bool {
    state.battle.is_none() && !state.engaging && state.encounter.is_none()
}

/// 지금 장소의 NPC (ID 순).
pub(super) fn view(state: &WorldState) -> Vec<NpcHere> {
    let Some(location) = place(state) else {
        return Vec::new();
    };
    let can_talk = can_talk(state);
    state
        .catalog
        .npcs_at(location)
        .map(|npc| NpcHere {
            npc_id: npc.id.clone(),
            name: npc.name.clone(),
            role: npc.role,
            can_talk,
            bond: affinity::band(state, &npc.id),
        })
        .collect()
}
