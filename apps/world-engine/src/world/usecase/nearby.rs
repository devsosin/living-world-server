//! 주변 계산과 발행 (D-010~D-012): 월드 상태에서 `rules::perception` 으로 읽은 순간의 목록을 만들고,
//! 스냅샷 `nearby` 와 비버전 메시지 `nearby_updated` 로 내보낸다. 목록은 저장하지 않는다.

use living_world_domain::ids::{SkillId, TrailId};
use living_world_domain::map::{MapPoint, Terrain};
use living_world_domain::roamer::{Attitude, RoamerId, RoamerKind, Tier};
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::{NearbyEntry, NearbyId, NearbyKind, NearbyMessage, NearbyView};
use living_world_rules::movement::resting_point;
use living_world_rules::perception::{
    OUTER_FACTOR, Perception, SightKind, Sighting, Subject, TREND_WINDOW_MINUTES, Viewpoint,
    approach_reached, perceive_scaled, trace_discovery_factor,
};
use living_world_rules::trail::{scouting_radius_factor, trail_signs};

use super::encounter_lock;
use super::engage::variants;
use super::investigate::{SCOUTING, TRACKING};
use super::scene::NearbyArt;
use crate::world::constants::NEARBY_INTERVAL_MINUTES;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

const ROAMER_PREFIX: &str = "rm_";
const TRAIL_PREFIX: &str = "tr_";

/// `now` 의 주변 목록. 전투 중(시작 직전 포함)이거나 캐릭터 위치를 알 수 없으면 `None`.
pub(super) fn view(state: &WorldState, now: GameTime) -> Option<NearbyView> {
    if state.battle.is_some() || state.engaging {
        return None;
    }
    Some(to_view(state, perceive_at(state, now)?, now))
}

/// `now` 에 캐릭터가 지각하는 것 (전투 여부는 보지 않는다). 이동 서술도 같은 계산을 쓴다.
pub(super) fn perceive_at(state: &WorldState, now: GameTime) -> Option<Perception> {
    let viewpoint = viewpoint(state, now)?;
    let terrain = state
        .map
        .terrain
        .terrain_at(viewpoint.point)
        .unwrap_or(Terrain::Plain);
    // 달리는 중에는 흔적을 놓치기 쉽다 (D-005).
    let trace_factor = state
        .travel
        .as_ref()
        .map_or(1.0, |travel| trace_discovery_factor(travel.mode_at(now)));
    // 정찰 숙련이 반경에 곱해지고, 체인의 다음 흔적 지점이 `sign` 항목으로 더해진다 (design/21·22).
    let mastery = |skill: &str| state.character.mastery_of(&SkillId::new(skill));
    let mut perception = perceive_scaled(
        &state.map,
        &state.roamers,
        state.world_seed,
        viewpoint,
        terrain,
        trace_factor,
        scouting_radius_factor(mastery(SCOUTING)),
    );
    let signs = trail_signs(
        &state.catalog.trails,
        &state.character.trail_progress,
        &state.character.exploration,
        viewpoint,
        perception.radius_km,
        OUTER_FACTOR,
        mastery(TRACKING),
    );
    if !signs.is_empty() {
        perception.sightings.extend(signs);
        perception
            .sightings
            .sort_by(|a, b| a.distance_km.total_cmp(&b.distance_km));
    }
    Some(perception)
}

/// 갱신을 요청한다. `immediate`: 이동 시작·정지·접촉 종료 (간격과 상관없이 즉시 1회).
pub(super) fn request(state: &mut WorldState, immediate: bool) {
    state.nearby.request(immediate);
}

/// 주기 갱신 작업 처리: 멈춰 있어도 게임 10분마다 갱신을 요청하고 다음 작업을 예약한다.
/// 직전 발행 후 10분이 안 됐으면 요청하지 않고 발행할 수 있는 시각으로 다시 예약한다.
/// 만기가 한참 지났으면(따라잡기) 현재 시각 뒤 첫 시점으로 건너뛴다 (반복·폭주 없음).
pub(super) fn refresh(state: &mut WorldState, due: GameTime, now: GameTime) {
    let interval = NEARBY_INTERVAL_MINUTES * SECONDS_PER_MINUTE;
    let next = match state.nearby.next_allowed() {
        None => {
            state.nearby.anchor(now);
            GameTime(now.0 + interval)
        }
        Some(allowed) if allowed > due => allowed,
        Some(_) => {
            request(state, false);
            GameTime(due.0 + (now.0.saturating_sub(due.0) / interval + 1) * interval)
        }
    };
    state.jobs.schedule(next, JobKind::NearbyRefresh);
}

/// 쌓인 요청을 한 번만 보낸다. 처리하는 동안 만기 작업이 여러 개 지나갔어도 최신 시각 목록 하나다.
pub(super) fn flush(state: &mut WorldState, now: GameTime) {
    if !state.nearby.take_due(now) {
        return;
    }
    if let Some(view) = view(state, now) {
        state
            .nearby
            .publish(NearbyMessage::NearbyUpdated(view), now);
    }
}

/// 보는 쪽: `at` 의 캐릭터 지점과 직전 판정 시각의 지점.
fn viewpoint(state: &WorldState, now: GameTime) -> Option<Viewpoint> {
    let before = GameTime(
        now.0
            .saturating_sub(TREND_WINDOW_MINUTES * SECONDS_PER_MINUTE),
    );
    Some(Viewpoint {
        point: character_point(state, now)?,
        previous_point: character_point(state, before)?,
        now,
    })
}

/// `at` 시점의 캐릭터 좌표: 이동 중이면 경로 위 보간 지점, 아니면 멈춘 좌표.
pub(in crate::world) fn character_point(state: &WorldState, at: GameTime) -> Option<MapPoint> {
    match &state.travel {
        Some(travel) => Some(travel.sample(at).point),
        None => resting_point(&state.map, &state.character.position),
    }
}

/// 개체의 주변 항목 ID (`rm_<번호>`).
pub(super) fn roamer_ref(id: RoamerId) -> NearbyId {
    NearbyId(format!("{ROAMER_PREFIX}{}", id.0))
}

/// 주변 항목 ID 에서 개체 번호를 읽는다 (개체가 아니면 `None`).
pub(super) fn roamer_from_ref(id: &str) -> Option<RoamerId> {
    id.strip_prefix(ROAMER_PREFIX)?.parse().ok().map(RoamerId)
}

/// 체인 흔적 지점의 주변 항목 ID (`tr_<체인>_<번호>`, 번호는 1 부터).
pub(super) fn trail_ref(trail: &TrailId, index: usize) -> NearbyId {
    NearbyId(format!("{TRAIL_PREFIX}{}_{}", trail.0, index + 1))
}

/// 주변 항목 ID 에서 체인 흔적 지점을 읽는다 (체인 흔적이 아니면 `None`).
pub(super) fn trail_from_ref(id: &str) -> Option<(TrailId, usize)> {
    let (trail, number) = id.strip_prefix(TRAIL_PREFIX)?.rsplit_once('_')?;
    let index = number.parse::<usize>().ok()?.checked_sub(1)?;
    Some((TrailId::new(trail), index))
}

/// 주변 항목 ID.
pub(super) fn entry_id(subject: &Subject) -> NearbyId {
    match subject {
        Subject::Roamer(id) => roamer_ref(*id),
        Subject::Landmark(id) => NearbyId(format!("loc_{}", id.0)),
        Subject::Trail { trail, index } => trail_ref(trail, *index),
    }
}

/// `now` 에 다가갈 수 있는(가까움·먼 곳 단계) 개체를 찾는다. 흔적(`Sign`)은 개체를 드러내지 않아 뺀다.
pub(super) fn approachable(state: &WorldState, now: GameTime, id: RoamerId) -> bool {
    perceive_at(state, now).is_some_and(|perception| {
        perception
            .sightings
            .iter()
            .any(|s| s.subject == Subject::Roamer(id) && s.tier != Tier::Sign)
    })
}

/// 다가갈 수 있는 개체가 하나라도 있는가.
pub(super) fn any_approachable(state: &WorldState, now: GameTime) -> bool {
    perceive_at(state, now).is_some_and(|perception| {
        perception.sightings.iter().any(|s| match s.subject {
            Subject::Roamer(_) => s.tier != Tier::Sign,
            Subject::Trail { .. } => true,
            Subject::Landmark(_) => false,
        })
    })
}

fn to_view(state: &WorldState, perception: Perception, now: GameTime) -> NearbyView {
    let art = NearbyArt::new(state, now);
    NearbyView {
        radius_km: perception.radius_km,
        entries: perception
            .sightings
            .into_iter()
            .map(|sighting| {
                let notable = notable(state, &sighting);
                let engaged = engaged(state, &sighting);
                let engageable = !engaged && engageable(&sighting);
                let entry = entry(sighting);
                NearbyEntry {
                    notable,
                    engageable,
                    engaged,
                    art: art.pick(entry.kind, &entry.id.0),
                    ..entry
                }
            })
            .collect(),
        as_of_seconds: now,
    }
}

/// 다른 플레이어의 전투가 잠근 개체인가 ("조우 중", D-190).
fn engaged(state: &WorldState, sighting: &Sighting) -> bool {
    matches!(&sighting.subject, Subject::Roamer(id) if encounter_lock::engaged(state, *id))
}

/// 적대·가시 몬스터가 전투를 시작할 수 있을 만큼 가깝다 (`approach_nearby` 접촉 확정 거리와 같은 0.5 km, design/29 5.3).
fn engageable(sighting: &Sighting) -> bool {
    sighting.kind == SightKind::Roamer(RoamerKind::MonsterGroup)
        && sighting.attitude == Attitude::Hostile
        && approach_reached(sighting.distance_km)
}

/// 가까운 몬스터 무리의 대표 개체(0번 자리)가 특이 이상이면 `Some(true)` (D-045, V3-A). 등급·칭호는 싣지 않는다.
pub(super) fn notable(state: &WorldState, sighting: &Sighting) -> Option<bool> {
    let (Subject::Roamer(id), Tier::Near) = (&sighting.subject, sighting.tier) else {
        return None;
    };
    let roamer = state.roamers.iter().find(|roamer| roamer.id == *id)?;
    if roamer.kind != RoamerKind::MonsterGroup {
        return None;
    }
    variants::roamer_lead(state, roamer)
        .is_some_and(|variant| variant.is_notable())
        .then_some(true)
}

fn entry(sighting: Sighting) -> NearbyEntry {
    let id = entry_id(&sighting.subject);
    let location_id = match &sighting.subject {
        Subject::Landmark(id) => Some(id.clone()),
        Subject::Roamer(_) | Subject::Trail { .. } => None,
    };
    NearbyEntry {
        id,
        kind: kind(sighting.kind),
        tier: sighting.tier,
        label: sighting.label,
        size: sighting.size,
        attitude: sighting.attitude,
        bearing: sighting.bearing,
        distance_km: sighting.distance_km,
        trend: sighting.trend,
        location_id,
        notable: None,
        engageable: false,
        engaged: false,
        art: None,
    }
}

fn kind(kind: SightKind) -> NearbyKind {
    match kind {
        SightKind::Landmark => NearbyKind::Landmark,
        SightKind::Sign => NearbyKind::Sign,
        SightKind::Roamer(RoamerKind::MonsterGroup) => NearbyKind::MonsterGroup,
        SightKind::Roamer(RoamerKind::Traveller) => NearbyKind::Traveller,
        SightKind::Roamer(RoamerKind::Caravan) => NearbyKind::Caravan,
        SightKind::Roamer(RoamerKind::Patrol) => NearbyKind::Patrol,
    }
}

/// `now` 에 보이는 체인 흔적 지점의 위치 (보이지 않으면 `None`).
pub(super) fn visible_trail_point(
    state: &WorldState,
    now: GameTime,
    trail: &TrailId,
    index: usize,
) -> Option<MapPoint> {
    let seen = perceive_at(state, now)?.sightings.iter().any(|s| {
        matches!(&s.subject, Subject::Trail { trail: t, index: i } if t == trail && *i == index)
    });
    seen.then(|| {
        state
            .catalog
            .trails
            .iter()
            .find(|t| &t.id == trail)?
            .waypoints
            .get(index)
            .copied()
    })?
}
