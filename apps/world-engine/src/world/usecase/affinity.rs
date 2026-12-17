//! NPC 호감도 (design/35 §3, D-155 B): 창이 열린 정문 훈련장의 허수아비 타격·아르바이트 완료·첫 대화가 하이델의 호감도를 올린다.
//! 값은 서버만 안다. 밖으로 나가는 것은 구간이 바뀔 때의 `npc_bond_changed`(구간 ID)와 스냅샷의 구간 ID 뿐이다.
//! 규칙(증가량·하루 한도·구간 경계)은 `rules::affinity` 가 정하고 여기는 창·접속 조건을 확인해 상태에 잇는다.

use living_world_domain::ids::NpcId;
use living_world_domain::npc::AffinityBand;
use living_world_protocol::EventBody;
use living_world_rules::affinity::{self, BandChange, band_of, stage_of};
use living_world_rules::training::open_stage;

use super::stage;
use crate::world::types::WorldState;

/// 이 NPC 가 호감도를 쌓는 NPC 이면 지금 구간.
pub(super) fn band(state: &WorldState, npc: &NpcId) -> Option<AffinityBand> {
    stage_of(&state.catalog.training_stages, &npc.0).map(|_| band_of(&state.character, &npc.0))
}

/// 허수아비 타격 한 번 (창이 열린 단계 장소·접속 중일 때만). 구간이 바뀌면 이벤트를 돌려준다.
pub(super) fn strike(state: &mut WorldState, day: u64) -> Option<(String, EventBody)> {
    if state.catching_up || !state.signal.connected() {
        return None;
    }
    let stage = open_stage(
        &state.catalog.training_stages,
        stage::location(state),
        state.character.level,
    )?
    .clone();
    let change = affinity::credit_hit(&mut state.character, &stage, day)?;
    Some(changed(&stage.affinity.npc, change))
}

/// 아르바이트 완료 (창이 열린 단계 장소에서 끝낸 것만 센다). 구간이 바뀌면 이벤트를 돌려준다.
pub(super) fn job(
    state: &mut WorldState,
    giver: Option<&str>,
    day: u64,
) -> Option<(String, EventBody)> {
    let npc = giver?;
    stage::location(state).filter(|place| {
        open_stage(
            &state.catalog.training_stages,
            Some(place),
            state.character.level,
        )
        .is_some()
    })?;
    let stage = stage_of(&state.catalog.training_stages, npc)?.clone();
    let change = affinity::credit_job(&mut state.character, &stage, day)?;
    Some(changed(npc, change))
}

/// 첫 대화 (한 번). 구간이 바뀌면 이벤트를 남긴다.
pub(super) fn first_talk(state: &mut WorldState, npc: &NpcId, day: u64) {
    let Some(stage) = stage_of(&state.catalog.training_stages, &npc.0).cloned() else {
        return;
    };
    if let Some(change) = affinity::credit_first_talk(&mut state.character, &stage.affinity, day) {
        let (text, body) = changed(&npc.0, change);
        state.append_event(text, body);
    }
}

fn changed(npc: &str, change: BandChange) -> (String, EventBody) {
    (
        "교관 하이델이 당신을 대하는 태도가 달라졌다.".to_owned(),
        EventBody::NpcBondChanged {
            npc_id: NpcId::new(npc),
            band: change.to,
        },
    )
}
