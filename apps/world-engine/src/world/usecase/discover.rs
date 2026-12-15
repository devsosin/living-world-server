//! 숨은 장소 발견 (design/22, D-031): 체인의 단서가 필요 수에 닿으면 던전 입구가 캐릭터별로 드러난다.
//! 발견한 장소는 `move_to_location` 으로 갈 수 있고(미발견은 알 수 없는 장소), 스냅샷 `places`·`dungeon_entrances` 에 실린다.

use living_world_domain::ids::{LocationId, TrailId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use living_world_domain::world::HiddenLocation;
use living_world_protocol::{
    DiscoveredPlace, DungeonEntrance, DungeonId as WireDungeonId, EventBody, PlaceId, PlaceKind,
    PlacesView, TrailHint, TrailId as WireTrailId, TrailView,
};
use living_world_rules::dungeon::ENTRANCE_RANGE_KM;
use living_world_rules::skill::SkillEvent;
use living_world_rules::trail::{clues_needed, next_hint};

use super::emit::emit;
use super::investigate::{TRACKING, mastery};
use super::josa::{attach, eul_reul};
use super::{nearby, skills};
use crate::world::types::WorldState;

/// 필요한 단서를 모은 체인 가운데 아직 드러나지 않은 장소를 모두 드러낸다 (보통 방금 조사한 체인 하나).
/// 첫 체인 완주는 추적 스킬의 발견 조건이다.
pub(super) fn reveal_completed(state: &mut WorldState) {
    let needed = clues_needed(mastery(state, TRACKING));
    let ready: Vec<TrailId> = state
        .character
        .trail_progress
        .iter()
        .filter(|progress| progress.clues >= needed)
        .map(|progress| progress.trail.clone())
        .collect();
    for trail in ready {
        let hidden = state
            .catalog
            .trails
            .iter()
            .find(|t| t.id == trail)
            .and_then(|t| {
                state
                    .catalog
                    .hidden_locations
                    .iter()
                    .find(|h| h.id == t.hidden_location)
            })
            .cloned();
        if let Some(hidden) = hidden
            && !state.character.discovered_places.contains(&hidden.id)
        {
            reveal(state, &hidden);
        }
    }
}

fn reveal(state: &mut WorldState, hidden: &HiddenLocation) {
    state.character.discovered_places.push(hidden.id.clone());
    emit(
        state,
        format!("{} 찾았다.", attach(&hidden.name, eul_reul)),
        EventBody::PlaceDiscovered {
            place: place_view(hidden),
        },
    );
    skills::on_event(state, SkillEvent::TrailChainCompleted);
}

/// 발견한 숨은 장소의 위치 (미발견이면 `None`: 이동·스냅샷에서 숨긴다).
pub(super) fn discovered_point(state: &WorldState, id: &LocationId) -> Option<MapPoint> {
    state
        .character
        .discovered_places
        .contains(id)
        .then(|| hidden(state, id))
        .flatten()
        .map(|hidden| hidden.point)
}

/// 스냅샷 `places`: 발견한 장소와 진행 중인 체인(단서가 있고 아직 끝나지 않은 것, 다음 지점 힌트). 없으면 `None`.
pub(super) fn places_view(state: &WorldState, now: GameTime) -> Option<PlacesView> {
    let tracking = mastery(state, TRACKING);
    let from = nearby::character_point(state, now);
    let trails: Vec<TrailView> = state
        .character
        .trail_progress
        .iter()
        .filter(|progress| progress.clues < clues_needed(tracking))
        .filter_map(|progress| {
            let trail = state
                .catalog
                .trails
                .iter()
                .find(|t| t.id == progress.trail)?;
            let hint =
                from.zip(trail.waypoints.get(progress.clues as usize))
                    .map(|(from, next)| {
                        let (bearing, distance_km) = next_hint(from, *next, tracking);
                        TrailHint {
                            bearing,
                            distance_km,
                        }
                    });
            Some(TrailView {
                trail_id: WireTrailId::new(progress.trail.0.clone()),
                clues: progress.clues,
                needed: clues_needed(tracking),
                hint,
            })
        })
        .collect();
    let discovered_places: Vec<DiscoveredPlace> = state
        .character
        .discovered_places
        .iter()
        .filter_map(|id| hidden(state, id))
        .map(place_view)
        .collect();
    (!trails.is_empty() || !discovered_places.is_empty()).then_some(PlacesView {
        discovered_places,
        trails,
    })
}

/// 스냅샷 `dungeon_entrances`: 발견한 입구에 서 있을 때만 그 던전.
pub(super) fn entrances_view(state: &WorldState, now: GameTime) -> Vec<DungeonEntrance> {
    let Some(here) = nearby::character_point(state, now) else {
        return Vec::new();
    };
    state
        .catalog
        .dungeons
        .iter()
        .filter(|dungeon| {
            discovered_point(state, &dungeon.entrance)
                .is_some_and(|point| point.distance(here) <= ENTRANCE_RANGE_KM)
        })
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

fn hidden<'a>(state: &'a WorldState, id: &LocationId) -> Option<&'a HiddenLocation> {
    state.catalog.hidden_locations.iter().find(|h| &h.id == id)
}

fn place_view(hidden: &HiddenLocation) -> DiscoveredPlace {
    DiscoveredPlace {
        id: PlaceId::new(hidden.id.0.clone()),
        name: hidden.name.clone(),
        kind: PlaceKind::Dungeon,
        point: hidden.point,
    }
}
