//! 멈춰 있는 위치의 지도 좌표 (새 이동의 출발점).

use living_world_domain::map::{GameMap, MapPoint};
use living_world_domain::time::Position;

use super::pathing::route_seconds;

/// 위치가 멈춘 상태(노드·지점·경로 위 정지)면 그 좌표. 경로 위 정지는 지나온 시간만큼 도로 위를
/// 보간한다. 이동 중이거나 경로·끝점이 지도와 안 맞으면 `None`.
pub fn resting_point(map: &GameMap, position: &Position) -> Option<MapPoint> {
    match position {
        Position::AtNode { location } => map.location(location).map(|node| node.point),
        Position::AtPoint { point } => Some(*point),
        Position::StoppedOnRoute {
            route,
            from,
            to,
            traveled_seconds,
        } => {
            let route = map.route(route)?;
            if route.other_end(from)? != to {
                return None;
            }
            let total = route_seconds(map, route)? as f64;
            let fraction = (*traveled_seconds as f64 / total).clamp(0.0, 1.0);
            let start = map.location(from)?.point;
            let end = map.location(to)?.point;
            Some(start.lerp(end, fraction))
        }
        Position::OnRoute { .. } | Position::OnPath { .. } => None,
    }
}
