//! 상태를 응답 모양으로 읽는 도우미: 가능한 행동, 진행 중 이동.

use living_world_domain::ids::LocationId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use living_world_protocol::{ActionId, Movement, PathView};
use living_world_rules::actions::{ActionContext, ActionOption, ArmyOption, available_actions};
use living_world_rules::movement::TravelKind;
use living_world_rules::state::Engagement;

use crate::world::types::WorldState;

/// 이 거리(km) 안이면 "근처" 라고만 말한다.
const NEAR_KM: f64 = 1.0;

/// 이 엔진이 지금 처리하는 행동 중, 지금 요청할 수 있는 것 (중복 없이 후보 순서대로).
/// 조우 뒤 전투가 시작되기 전(`engaging`)과 전투 중에는 월드 행동을 모두 거절하므로 비워 둔다.
pub(super) fn available_ids(state: &WorldState, now: GameTime) -> Vec<ActionId> {
    if state.battle.is_some() || state.engaging {
        return Vec::new();
    }
    let context = ActionContext {
        map: &state.map,
        character: &state.character,
        army: &state.army,
        pending: &state.pending,
        engagement: Engagement::Free,
        battle: None,
        now,
    };
    let mut ids = Vec::new();
    for option in available_actions(&context) {
        if let Some(id) = supported_id(&option)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    // 전술 프리셋은 전투 밖이면 언제나 바꿀 수 있다 (다음 전투부터 적용).
    ids.push(ActionId::SetTactic);
    ids
}

/// 후보 → 행동 ID. 열람·전투 입력은 이 경로가 받지 않으므로 `None`.
fn supported_id(option: &ActionOption) -> Option<ActionId> {
    match option {
        ActionOption::Move { .. } => Some(ActionId::MoveToLocation),
        ActionOption::MovePoint => Some(ActionId::MoveToPoint),
        ActionOption::CancelMove => Some(ActionId::CancelMove),
        ActionOption::Army(ArmyOption::EnlistPending { .. }) => Some(ActionId::EnlistUnit),
        ActionOption::Army(ArmyOption::ReleasePending { .. } | ArmyOption::ReleaseUnit { .. }) => {
            Some(ActionId::ReleaseUnit)
        }
        ActionOption::Army(ArmyOption::Replace { .. }) => Some(ActionId::ReplaceUnit),
        ActionOption::View(_) | ActionOption::Combat(_) => None,
    }
}

/// 이동 중이면 `now` 시점의 진행 지점을 담은 그 이동, 아니면 (정지 포함) `None`.
/// 경로(`path`)는 노선 이동에도 한 구간짜리로 싣고, 노선 이동은 `route`·`from`·`to` 도 채운다.
pub(super) fn movement_view(state: &WorldState, now: GameTime) -> Option<Movement> {
    let travel = state.travel.as_ref()?;
    let (route, from, to) = match &travel.kind {
        TravelKind::Route { route, from, to } => {
            (Some(route.clone()), Some(from.clone()), Some(to.clone()))
        }
        TravelKind::Free => (None, None, None),
    };
    Some(Movement {
        route,
        from,
        to,
        path: Some(PathView::from(&travel.path)),
        started_at_seconds: travel.departed_at,
        arrives_at_seconds: travel.arrives_at(),
        progress: travel.fraction(now),
        point: travel.sample(now).point,
    })
}

/// 장소 이름 (지도에 없으면 ID 그대로).
pub(super) fn place_name(state: &WorldState, id: &LocationId) -> String {
    state
        .map
        .location(id)
        .map_or_else(|| id.0.clone(), |location| location.name.clone())
}

/// 지도 위 지점을 말로 옮긴다: 가장 가까운 장소 이름 + 8방위 + 반올림한 km 거리.
/// 1 km 미만이면 "<장소> 근처", 장소가 없는 지도면 "지도 위 한 지점".
pub(super) fn point_phrase(state: &WorldState, point: MapPoint) -> String {
    let Some((place, distance)) = state.map.nearest_location(point) else {
        return "지도 위 한 지점".to_owned();
    };
    if distance < NEAR_KM {
        return format!("{} 근처", place.name);
    }
    let direction = compass(place.point, point);
    format!("{} {direction}쪽 {}km 지점", place.name, distance.round())
}

/// `from` 에서 본 `to` 의 방위. 지도는 화면 좌표라 y 가 작은 쪽이 북쪽이다.
fn compass(from: MapPoint, to: MapPoint) -> &'static str {
    const NAMES: [&str; 8] = ["북", "북동", "동", "남동", "남", "남서", "서", "북서"];
    let degrees = (to.x - from.x).atan2(from.y - to.y).to_degrees();
    let sector = (degrees / 45.0).round().rem_euclid(8.0) as usize;
    NAMES[sector % NAMES.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::repository::builtin_state;

    #[test]
    fn compass_points_north_toward_smaller_y() {
        let origin = MapPoint { x: 30.0, y: 30.0 };
        let at = |x: f64, y: f64| compass(origin, MapPoint { x, y });
        assert_eq!(at(30.0, 20.0), "북");
        assert_eq!(at(40.0, 20.0), "북동");
        assert_eq!(at(40.0, 30.0), "동");
        assert_eq!(at(40.0, 40.0), "남동");
        assert_eq!(at(30.0, 40.0), "남");
        assert_eq!(at(20.0, 40.0), "남서");
        assert_eq!(at(20.0, 30.0), "서");
        assert_eq!(at(20.0, 20.0), "북서");
    }

    #[test]
    fn a_point_is_phrased_relative_to_the_nearest_place_without_coordinates() {
        let state = builtin_state().unwrap();
        let place = state.map.locations[0].clone();
        let near = point_phrase(&state, place.point);
        assert_eq!(near, format!("{} 근처", place.name));
        let far = MapPoint {
            x: place.point.x + 5.0,
            y: place.point.y,
        };
        let text = point_phrase(&state, far);
        assert!(text.ends_with("km 지점"), "{text}");
        assert!(!text.contains('(') && !text.contains(','), "{text}");
    }
}
