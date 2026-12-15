//! 지도 좌표를 바꾼 뒤 옛 저장본의 위치를 안전하게 옮긴다 (D-075: 오크 거점·길목을 북쪽 구릉으로 이전).
//! 지도는 저장하지 않고 부팅 때 정적 월드에서 읽으므로, 옮겨진 장소에 `at_node` 로 서 있던 캐릭터는
//! 아무 처리 없이는 수십 km 를 순간이동한다. `map_revision` 이 현재보다 작은 저장본에만 한 번 적용한다.

use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;

use crate::world::types::WorldState;

/// 저장 문서에 적는 지도 개정 번호. 0 = 지도 이전 전의 저장본.
pub(super) const MAP_REVISION: u32 = 1;

/// 옮겨진 장소와 그 옛 좌표 (개정 0 지도).
const MOVED: [(&str, MapPoint); 3] = [
    ("gray_gorge", MapPoint { x: 32.0, y: 55.0 }),
    ("redfang_camp", MapPoint { x: 34.0, y: 52.0 }),
    ("gray_pass", MapPoint { x: 37.0, y: 53.0 }),
];

/// 옮겨진 장소에 닿는 경로 (양 끝 중 하나가 옮겨졌다).
const MOVED_ROUTES: [&str; 4] = [
    "north_forest_gorge",
    "east_road_gorge",
    "gorge_redfang_camp",
    "gorge_gray_pass",
];

/// 옮겨진 장소에 `at_node` 로 있던 캐릭터는 같은 좌표의 `at_point` 로 남는다 (제자리에 머문다, 이제는 숲이다).
/// 옮겨진 경로 위(`on_route`·`stopped_on_route`)에 있었다면 그 구간의 출발 지점에 선다 (진행은 사라진다).
/// 옮겨진 경로·장소를 향하던 이동 기록은 버린다. 다른 위치는 건드리지 않는다.
pub(super) fn relocate(state: &mut WorldState) {
    let moved_route = |route: &str| MOVED_ROUTES.contains(&route);
    let old_point = |id: &str| {
        MOVED
            .iter()
            .find(|(moved, _)| *moved == id)
            .map(|(_, point)| *point)
    };
    let point_of = |state: &WorldState, id: &str| {
        old_point(id).or_else(|| {
            state
                .map
                .locations
                .iter()
                .find(|location| location.id.0 == id)
                .map(|location| location.point)
        })
    };
    let landing = match &state.character.position {
        Position::AtNode { location } => old_point(&location.0),
        Position::OnRoute { route, from, .. } | Position::StoppedOnRoute { route, from, .. }
            if moved_route(&route.0) =>
        {
            point_of(state, &from.0)
        }
        _ => None,
    };
    let touched_route = matches!(
        &state.character.position,
        Position::OnRoute { route, .. } | Position::StoppedOnRoute { route, .. }
            if moved_route(&route.0)
    );
    if let Some(point) = landing {
        state.character.position = Position::AtPoint { point };
    }
    if landing.is_some() || touched_route {
        state.travel = None;
    }
    let stale_resume = state.resume.as_ref().is_some_and(|resume| {
        resume
            .destination
            .as_ref()
            .is_some_and(|id| old_point(&id.0).is_some())
            || resume.route.as_ref().is_some_and(|id| moved_route(&id.0))
    });
    if stale_resume || landing.is_some() {
        state.resume = None;
    }
}
