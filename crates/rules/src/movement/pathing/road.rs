//! 도로(Route) 위 이동: 거리·시간은 양 끝 장소 좌표에서 파생한다 (좌표가 거리의 단일 기준).

use living_world_domain::ids::LocationId;
use living_world_domain::map::{GameMap, MapPoint, Route};

use super::constants::{BASE_ROAD_SPEED_KMH, ROAD_MULTIPLIER, SECONDS_PER_HOUR};
use super::field::sample_line;
use super::mode::MovementMode;
use super::path::{TravelPath, TravelSegment};

/// 도로 위 `distance_km` 를 `mode` 로 가는 데 걸리는 게임 초.
pub fn road_seconds(distance_km: f64, mode: MovementMode) -> u64 {
    let speed = BASE_ROAD_SPEED_KMH * mode.profile().speed_multiplier * ROAD_MULTIPLIER;
    (distance_km / speed * SECONDS_PER_HOUR).round() as u64
}

/// `from` 끝에서 반대편 끝까지 도로를 따라 가는 한 구간짜리 경로. `from` 이 경로의 끝이 아니거나
/// 끝 장소가 지도에 없으면 `None`.
pub fn route_path(
    map: &GameMap,
    mode: MovementMode,
    route: &Route,
    from: &LocationId,
) -> Option<TravelPath> {
    let to = route.other_end(from)?;
    let start = map.location(from)?.point;
    let end = map.location(to)?.point;
    let distance_km = start.distance(end);
    Some(TravelPath {
        mode,
        points: vec![start, end],
        segments: vec![TravelSegment {
            distance_km,
            seconds: road_seconds(distance_km, mode),
        }],
    })
}

/// 걷기로 경로(도로) 전체를 가는 데 걸리는 게임 초. 끝 장소가 지도에 없으면 `None`.
pub fn route_seconds(map: &GameMap, route: &Route) -> Option<u64> {
    let length = map.route_length_km(route)?;
    Some(road_seconds(length, MovementMode::Walk))
}

/// `point` 가 놓인 도로. 차단되지 않은 경로 중 그 지점의 칸을 지나는 것 가운데 가장 가까운 것
/// (같으면 지도의 경로 순서가 앞선 것). 도로 위가 아니면 `None`.
pub fn road_route_at(map: &GameMap, point: MapPoint) -> Option<&Route> {
    let cell = map.terrain.cell_of(point)?;
    map.routes
        .iter()
        .filter(|route| !route.blocked)
        .filter_map(|route| {
            let a = map.location(&route.a)?.point;
            let b = map.location(&route.b)?.point;
            sample_line(a, b)
                .into_iter()
                .any(|sample| map.terrain.cell_of(sample) == Some(cell))
                .then(|| (distance_to_segment(point, a, b), route))
        })
        .min_by(|(near, _), (far, _)| near.total_cmp(far))
        .map(|(_, route)| route)
}

/// 점에서 선분 `a`–`b` 까지의 거리.
fn distance_to_segment(point: MapPoint, a: MapPoint, b: MapPoint) -> f64 {
    let length_squared = (b.x - a.x).powi(2) + (b.y - a.y).powi(2);
    if length_squared == 0.0 {
        return point.distance(a);
    }
    let along = ((point.x - a.x) * (b.x - a.x) + (point.y - a.y) * (b.y - a.y)) / length_squared;
    point.distance(a.lerp(b, along.clamp(0.0, 1.0)))
}
