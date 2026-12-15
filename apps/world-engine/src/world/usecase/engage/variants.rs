//! 적 개체의 변이 (D-045 B): 월드 시드와 개체 키에서 결정론으로 굴리므로 재시작 뒤 전투를 다시 만들어도,
//! 접촉 전 주변 힌트에서도 같은 값이다. 보스(던전 보스 방의 우두머리)는 변이가 없다.

use living_world_domain::EntityId;
use living_world_domain::monster::{MonsterSpecies, Variant};
use living_world_domain::roamer::Roamer;
use living_world_rules::variant::{roamer_member_key, roll_variant};

use crate::world::types::WorldState;

/// 이 월드에서 `index` 번째 적(`foe_id`)의 변이 키: 배회 무리에서 온 조우면 무리 키, 아니면 개체 번호.
pub(in crate::world::usecase) fn key(state: &WorldState, foe_id: EntityId, index: u32) -> u64 {
    state
        .contact
        .and_then(|id| state.roamers.iter().find(|roamer| roamer.id == id))
        .map_or(foe_id.0, |roamer| member_key(roamer, index))
}

/// 배회 무리 `index` 번째 개체의 변이 키.
fn member_key(roamer: &Roamer, index: u32) -> u64 {
    roamer_member_key(roamer.id.0, roamer.respawn_at.map_or(0, |at| at.0), index)
}

/// 적 한 마리의 변이를 굴린다. 보스는 `None` (변이 없음).
pub(in crate::world::usecase) fn foe(
    state: &WorldState,
    foe_id: EntityId,
    index: u32,
    species: &MonsterSpecies,
    boss: bool,
) -> Option<Variant> {
    (!boss && has_variants(state)).then(|| roll(state, key(state, foe_id, index), species))
}

/// 배회 무리의 대표 개체(0번 자리)의 변이: 주변 `notable` 힌트의 근거 (V3-A).
pub(in crate::world::usecase) fn roamer_lead(
    state: &WorldState,
    roamer: &Roamer,
) -> Option<Variant> {
    if !has_variants(state) {
        return None;
    }
    let species = state.catalog.species(roamer.species.as_ref()?)?;
    Some(roll(state, member_key(roamer, 0), species))
}

/// 카탈로그에 변이 특성 정의가 있는가. 없으면(옛 카탈로그) 모든 개체가 일반 개체이고 편차도 없다.
fn has_variants(state: &WorldState) -> bool {
    !state.catalog.variant_traits.is_empty()
}

fn roll(state: &WorldState, key: u64, species: &MonsterSpecies) -> Variant {
    roll_variant(
        state.world_seed,
        key,
        species,
        &state.catalog.variant_titles,
        &state.catalog.variant_traits,
    )
}
