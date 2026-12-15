//! 개체 접촉 (D-010·D-015): 이동 중 판정 시각에 접근 확정 → 먼저 발견 순으로 살핀다.
//! 기습(개체 없는 위험도 난수)은 `encounter` 가 굴린다. 쿨다운은 먼저 발견에만 걸리고 접근에는 걸리지 않는다.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::map::MapPoint;
use living_world_domain::roamer::{Attitude, Roamer, RoamerId, RoamerKind};
use living_world_domain::time::GameTime;
use living_world_protocol::{Encounter, EncounterSource, EventBody, Narration, NarrationTrigger};
use living_world_rules::encounter::{GroupInput, PackPick, group_size};
use living_world_rules::movement::{effective_danger_at, in_cooldown};
use living_world_rules::perception::{approach_reached, notices, respawn_at, roamer_point};

use super::engage;
use super::text;
use crate::world::faction::danger_bonuses;
use crate::world::types::WorldState;

/// 열린 조우의 경위와, 개체에서 온 것이면 그 개체.
pub(super) struct Contact {
    pub encounter: Encounter,
    pub source: EncounterSource,
    pub roamer: Option<RoamerId>,
}

/// `at` 에 `point` 에 선 캐릭터가 개체와 접촉했는가: 접근 확정, 아니면 먼저 발견.
pub(super) fn find(state: &mut WorldState, point: MapPoint, at: GameTime) -> Option<Contact> {
    approached(state, point, at).or_else(|| noticed(state, point, at))
}

/// 조우 상대를 만든다 (D-053): 마릿수는 종 무리 크기·`danger`·플레이어 쪽 전력으로 정하고, 개체 번호는 마릿수만큼 연속 발급한다
/// (첫 번호가 `id`). 종이 카탈로그에 없으면 `None`.
pub(super) fn spawn(
    state: &mut WorldState,
    species: &MonsterSpeciesId,
    danger: u8,
    pick: PackPick,
) -> Option<Encounter> {
    let species = state.catalog.species(species)?;
    let allies = engage::setup::side_stats(state);
    let count = group_size(&GroupInput {
        foe: species.stats,
        pack: species.pack,
        allies: &allies,
        danger,
        pick,
    });
    let name = if count > 1 {
        format!("{} {count}마리", species.name)
    } else {
        species.name.clone()
    };
    let encounter = Encounter {
        id: EntityId(state.last_entity + 1),
        species: species.id.clone(),
        name,
        tameable: species.capturable,
        count,
    };
    state.last_entity += u64::from(count);
    Some(encounter)
}

/// `point` 의 실효 위험도 (지역 가산 포함).
pub(super) fn danger_at(state: &WorldState, point: MapPoint) -> u8 {
    effective_danger_at(&state.map, point, &danger_bonuses(&state.politics))
}

/// 전투가 끝났다: 이긴 전투면 상대 개체를 쓰러뜨린 것으로 보고 `respawn_at` 에 되살린다.
/// 도주·무승부·패배·틱 상한 종료는 개체를 그대로 둔다.
pub(super) fn settle_battle(state: &mut WorldState, victory: bool, now: GameTime) {
    let Some(id) = state.contact.take() else {
        return;
    };
    if !victory {
        return;
    }
    if let Some(roamer) = state.roamers.iter_mut().find(|roamer| roamer.id == id) {
        roamer.respawn_at = Some(respawn_at(now));
    }
}

/// 접근 중인 개체가 접촉 범위 안이면 접촉이 확정된다 (쿨다운과 무관). 사라진 개체면 접근을 끝낸다.
fn approached(state: &mut WorldState, point: MapPoint, at: GameTime) -> Option<Contact> {
    let id = state.approach?;
    let roamer = state.roamers.iter().find(|roamer| roamer.id == id)?.clone();
    let Some(there) = roamer_point(&state.map, &roamer, state.world_seed, at) else {
        state.approach = None;
        return None;
    };
    if !approach_reached(point.distance(there)) {
        return None;
    }
    state.approach = None;
    if hostile_group(&roamer) {
        fight(state, &roamer, point, EncounterSource::Approach)
    } else {
        meet(state, &roamer, at);
        None
    }
}

/// 적대 개체가 반경 안에서 먼저 발견한다 (쿨다운 중이면 건너뛴다). 가까운 개체부터, 한 번에 하나.
fn noticed(state: &mut WorldState, point: MapPoint, at: GameTime) -> Option<Contact> {
    if in_cooldown(state.encounter_cooldown_until, at) {
        return None;
    }
    let mut near: Vec<(f64, Roamer)> = state
        .roamers
        .iter()
        .filter(|roamer| hostile_group(roamer))
        .filter_map(|roamer| {
            let there = roamer_point(&state.map, roamer, state.world_seed, at)?;
            Some((point.distance(there), roamer.clone()))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    let (_, roamer) = near
        .into_iter()
        .find(|(distance, roamer)| notices(state.world_seed, roamer.id, at, *distance))?;
    fight(state, &roamer, point, EncounterSource::Noticed)
}

/// 전투가 되는 개체: 종이 있는 적대 몬스터 무리.
fn hostile_group(roamer: &Roamer) -> bool {
    roamer.kind == RoamerKind::MonsterGroup
        && roamer.attitude == Attitude::Hostile
        && roamer.species.is_some()
}

fn fight(
    state: &mut WorldState,
    roamer: &Roamer,
    point: MapPoint,
    source: EncounterSource,
) -> Option<Contact> {
    let danger = danger_at(state, point);
    let pick = PackPick::Size(roamer.size);
    let encounter = spawn(state, roamer.species.as_ref()?, danger, pick)?;
    Some(Contact {
        encounter,
        source,
        roamer: Some(roamer.id),
    })
}

/// 중립·우호 개체와의 만남: 전투 없이 서술 한 줄로 끝난다 (`state_version` 은 그대로).
fn meet(state: &mut WorldState, roamer: &Roamer, at: GameTime) {
    state.travel_log.travellers.insert(roamer.id, at);
    let line = text::roamer_met(&roamer.name);
    let narration = Narration {
        trigger: NarrationTrigger::TravellerSeen,
        terrain: None,
        location_id: None,
        remaining_km: None,
        variant: Some("meeting".to_owned()),
        text: line.clone(),
    };
    state.append_event(line, EventBody::Narration(narration));
}
