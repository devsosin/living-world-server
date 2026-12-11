//! 이동 중 위치를 경로 위에서 보간한 지도 좌표.

use super::graph::GameMap;
use super::types::MapPoint;
use crate::time::SECONDS_PER_MINUTE;
use crate::time::{GameTime, Position};

impl GameMap {
    /// 위치가 지도 위 어느 지점인지. 이동 중이면 경로를 따라 보간한다.
    /// 경로·끝점을 찾을 수 없거나 `from`/`to` 가 경로와 맞지 않으면 `None`.
    pub fn point_at(&self, position: &Position, now: GameTime) -> Option<MapPoint> {
        match position {
            Position::AtNode { location } => self.location(location).map(|node| node.point),
            Position::OnRoute {
                route,
                from,
                to,
                departed_at,
            } => {
                let route = self.route(route)?;
                if route.other_end(from)? != to {
                    return None;
                }
                let total = f64::from(route.duration_minutes) * SECONDS_PER_MINUTE as f64;
                let elapsed = now.seconds_since(*departed_at) as f64;
                let fraction = (elapsed / total).clamp(0.0, 1.0);
                let start = self.location(from)?.point;
                let end = self.location(to)?.point;
                Some(start.lerp(end, fraction))
            }
        }
    }
}
