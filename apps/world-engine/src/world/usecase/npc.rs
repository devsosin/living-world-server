//! 주요 NPC (design/08·21): 스냅샷 `npcs_here`. 대화 행동은 규칙 기반 대화 엔진(SRV-172)이 받는다.

use living_world_domain::time::Position;
use living_world_protocol::NpcHere;

use crate::world::types::WorldState;

/// 지금 장소의 NPC (ID 순). 이동 중이거나 던전 중이면 장소에 있는 것이 아니므로 비어 있다.
pub(super) fn view(state: &WorldState) -> Vec<NpcHere> {
    if state.travel.is_some() || state.character.dungeon_run.is_some() {
        return Vec::new();
    }
    let Position::AtNode { location } = &state.character.position else {
        return Vec::new();
    };
    let can_talk = state.battle.is_none() && !state.engaging && state.encounter.is_none();
    state
        .catalog
        .npcs_at(location)
        .map(|npc| NpcHere {
            npc_id: npc.id.clone(),
            name: npc.name.clone(),
            role: npc.role,
            can_talk,
        })
        .collect()
}
