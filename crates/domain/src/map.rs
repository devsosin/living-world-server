//! 지역·장소·경로와 노드·간선 그래프. 이동 판정은 그래프로, 좌표는 표시용 보간에 쓴다.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::constants::SECONDS_PER_MINUTE;
use crate::ids::{EncounterTableId, LocationId, RegionId, RouteId};
use crate::time::{GameTime, Position};

/// 지도 위 표시 좌표 (0~100 상대 좌표). 이동 진행 지점 보간에 쓰는 필수 값.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MapPoint {
    pub x: f64,
    pub y: f64,
}

impl MapPoint {
    /// `self` 에서 `other` 로 `fraction`(0~1) 만큼 간 지점.
    pub fn lerp(self, other: MapPoint, fraction: f64) -> MapPoint {
        MapPoint {
            x: self.x + (other.x - self.x) * fraction,
            y: self.y + (other.y - self.y) * fraction,
        }
    }
}

/// 장소의 성격.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    /// 시작 거점이 될 수 있는 안전한 마을·성문.
    Settlement,
    /// 숲·협곡 등 탐험 지역.
    Wilderness,
    /// 세력 거점.
    Stronghold,
    /// 교역로.
    TradeRoad,
}

/// 넓은 지역(왕국, 숲 등).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub name: String,
    /// 위험도 (1 안전 ~ 5 극위험).
    pub danger: u8,
    /// 분쟁 지역 여부 (설계상 세력 영향력 표시용).
    pub contested: bool,
}

/// 그래프의 노드.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub id: LocationId,
    pub name: String,
    pub region: RegionId,
    pub kind: LocationKind,
    pub danger: u8,
    /// 조우 테이블. 없으면 조우가 일어나지 않는다.
    pub encounter_table: Option<EncounterTableId>,
    pub point: MapPoint,
}

/// 그래프의 간선. 양방향이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub id: RouteId,
    pub a: LocationId,
    pub b: LocationId,
    pub distance_km: u32,
    /// 소요 게임 분.
    pub duration_minutes: u32,
    pub danger: u8,
    /// 차단 여부 (런타임에 사건이 바꾼다).
    pub blocked: bool,
}

impl Route {
    /// `from` 의 반대편 끝. `from` 이 이 경로의 끝이 아니면 `None`.
    pub fn other_end(&self, from: &LocationId) -> Option<&LocationId> {
        if &self.a == from {
            Some(&self.b)
        } else if &self.b == from {
            Some(&self.a)
        } else {
            None
        }
    }
}

/// 지도 데이터 검증 실패.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapError {
    #[error("지역 ID 중복: {0:?}")]
    DuplicateRegion(RegionId),
    #[error("장소 ID 중복: {0:?}")]
    DuplicateLocation(LocationId),
    #[error("경로 ID 중복: {0:?}")]
    DuplicateRoute(RouteId),
    #[error("장소 {location:?} 의 지역 {region:?} 이 없다")]
    UnknownRegion {
        location: LocationId,
        region: RegionId,
    },
    #[error("경로 {route:?} 의 끝 {location:?} 이 없다")]
    UnknownRouteEnd {
        route: RouteId,
        location: LocationId,
    },
    #[error("경로 {0:?} 의 양 끝이 같다")]
    RouteLoop(RouteId),
    #[error("경로 {0:?} 의 소요 시간이 0 이다")]
    ZeroDuration(RouteId),
    #[error("시작 위치 {0:?} 가 지도에 없다")]
    UnknownStart(LocationId),
    #[error("장소 {0:?} 에 시작 위치에서 도달할 수 없다")]
    Unreachable(LocationId),
}

/// 노드·간선 그래프로 된 정적 지도.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameMap {
    pub regions: Vec<Region>,
    pub locations: Vec<Location>,
    pub routes: Vec<Route>,
}

impl GameMap {
    /// ID 로 장소를 찾는다.
    pub fn location(&self, id: &LocationId) -> Option<&Location> {
        self.locations.iter().find(|location| &location.id == id)
    }

    /// ID 로 경로를 찾는다.
    pub fn route(&self, id: &RouteId) -> Option<&Route> {
        self.routes.iter().find(|route| &route.id == id)
    }

    /// `from` 에 이어진 (경로, 반대편 장소) 목록. 차단 여부는 거르지 않는다.
    pub fn neighbors<'a>(
        &'a self,
        from: &'a LocationId,
    ) -> impl Iterator<Item = (&'a Route, &'a LocationId)> {
        self.routes
            .iter()
            .filter_map(move |route| route.other_end(from).map(|end| (route, end)))
    }

    /// 데이터 일관성을 검사한다: ID 중복, 존재하지 않는 참조, 시작 위치에서의 도달 가능성.
    /// 도달 가능성은 `blocked` 를 무시한다 (차단은 일시적인 런타임 상태).
    ///
    /// # Errors
    /// 처음 발견한 문제를 `MapError` 로 돌려준다.
    pub fn validate(&self, start: &LocationId) -> Result<(), MapError> {
        self.validate_unique_ids()?;
        self.validate_references()?;
        if self.location(start).is_none() {
            return Err(MapError::UnknownStart(start.clone()));
        }
        self.validate_reachable(start)
    }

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

    fn validate_unique_ids(&self) -> Result<(), MapError> {
        let mut regions = HashSet::new();
        for region in &self.regions {
            if !regions.insert(&region.id) {
                return Err(MapError::DuplicateRegion(region.id.clone()));
            }
        }
        let mut locations = HashSet::new();
        for location in &self.locations {
            if !locations.insert(&location.id) {
                return Err(MapError::DuplicateLocation(location.id.clone()));
            }
        }
        let mut routes = HashSet::new();
        for route in &self.routes {
            if !routes.insert(&route.id) {
                return Err(MapError::DuplicateRoute(route.id.clone()));
            }
        }
        Ok(())
    }

    fn validate_references(&self) -> Result<(), MapError> {
        for location in &self.locations {
            if !self
                .regions
                .iter()
                .any(|region| region.id == location.region)
            {
                return Err(MapError::UnknownRegion {
                    location: location.id.clone(),
                    region: location.region.clone(),
                });
            }
        }
        for route in &self.routes {
            if route.a == route.b {
                return Err(MapError::RouteLoop(route.id.clone()));
            }
            if route.duration_minutes == 0 {
                return Err(MapError::ZeroDuration(route.id.clone()));
            }
            for end in [&route.a, &route.b] {
                if self.location(end).is_none() {
                    return Err(MapError::UnknownRouteEnd {
                        route: route.id.clone(),
                        location: end.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn validate_reachable(&self, start: &LocationId) -> Result<(), MapError> {
        let mut seen = HashSet::from([start]);
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for (_, next) in self.neighbors(current) {
                if seen.insert(next) {
                    pending.push(next);
                }
            }
        }
        match self
            .locations
            .iter()
            .find(|location| !seen.contains(&location.id))
        {
            Some(location) => Err(MapError::Unreachable(location.id.clone())),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(id: &str) -> Region {
        Region {
            id: RegionId::new(id),
            name: id.to_string(),
            danger: 1,
            contested: false,
        }
    }

    fn location(id: &str, x: f64) -> Location {
        Location {
            id: LocationId::new(id),
            name: id.to_string(),
            region: RegionId::new("r"),
            kind: LocationKind::Wilderness,
            danger: 1,
            encounter_table: None,
            point: MapPoint { x, y: 0.0 },
        }
    }

    fn route(id: &str, a: &str, b: &str, minutes: u32) -> Route {
        Route {
            id: RouteId::new(id),
            a: LocationId::new(a),
            b: LocationId::new(b),
            distance_km: 1,
            duration_minutes: minutes,
            danger: 1,
            blocked: false,
        }
    }

    fn line_map() -> GameMap {
        GameMap {
            regions: vec![region("r")],
            locations: vec![location("a", 0.0), location("b", 10.0), location("c", 20.0)],
            routes: vec![route("ab", "a", "b", 30), route("bc", "b", "c", 30)],
        }
    }

    fn start() -> LocationId {
        LocationId::new("a")
    }

    #[test]
    fn valid_map_passes() {
        assert_eq!(line_map().validate(&start()), Ok(()));
    }

    #[test]
    fn disconnected_location_is_reported() {
        let mut map = line_map();
        map.locations.push(location("island", 50.0));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::Unreachable(LocationId::new("island")))
        );
    }

    #[test]
    fn blocked_route_does_not_break_static_reachability() {
        let mut map = line_map();
        map.routes[1].blocked = true;
        assert_eq!(map.validate(&start()), Ok(()));
    }

    #[test]
    fn route_with_missing_end_is_reported() {
        let mut map = line_map();
        map.routes.push(route("bx", "b", "ghost", 10));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::UnknownRouteEnd {
                route: RouteId::new("bx"),
                location: LocationId::new("ghost"),
            })
        );
    }

    #[test]
    fn duplicate_ids_are_reported() {
        let mut map = line_map();
        map.locations.push(location("b", 5.0));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::DuplicateLocation(LocationId::new("b")))
        );
        let mut map = line_map();
        map.regions.push(region("r"));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::DuplicateRegion(RegionId::new("r")))
        );
        let mut map = line_map();
        map.routes.push(route("ab", "a", "c", 5));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::DuplicateRoute(RouteId::new("ab")))
        );
    }

    #[test]
    fn unknown_region_loop_zero_duration_and_start_are_reported() {
        let mut map = line_map();
        map.locations[0].region = RegionId::new("nowhere");
        assert!(matches!(
            map.validate(&start()),
            Err(MapError::UnknownRegion { .. })
        ));
        let mut map = line_map();
        map.routes.push(route("aa", "a", "a", 5));
        assert_eq!(
            map.validate(&start()),
            Err(MapError::RouteLoop(RouteId::new("aa")))
        );
        let mut map = line_map();
        map.routes[0].duration_minutes = 0;
        assert_eq!(
            map.validate(&start()),
            Err(MapError::ZeroDuration(RouteId::new("ab")))
        );
        assert_eq!(
            line_map().validate(&LocationId::new("nope")),
            Err(MapError::UnknownStart(LocationId::new("nope")))
        );
    }

    #[test]
    fn neighbors_follow_routes_in_both_directions() {
        let map = line_map();
        let from = LocationId::new("b");
        let ends: Vec<_> = map
            .neighbors(&from)
            .map(|(_, end)| end.0.as_str())
            .collect();
        assert_eq!(ends, ["a", "c"]);
    }

    #[test]
    fn point_on_route_is_interpolated_by_elapsed_time() {
        let map = line_map();
        let moving = Position::OnRoute {
            route: RouteId::new("ab"),
            from: LocationId::new("a"),
            to: LocationId::new("b"),
            departed_at: GameTime(1000),
        };
        let half = map.point_at(&moving, GameTime(1000 + 15 * 60)).unwrap();
        assert_eq!(half, MapPoint { x: 5.0, y: 0.0 });
        let before = map.point_at(&moving, GameTime(10)).unwrap();
        assert_eq!(before, MapPoint { x: 0.0, y: 0.0 });
        let after = map.point_at(&moving, GameTime(1000 + 10_000)).unwrap();
        assert_eq!(after, MapPoint { x: 10.0, y: 0.0 });
    }

    #[test]
    fn point_on_route_works_in_reverse_and_rejects_mismatched_ends() {
        let map = line_map();
        let reverse = Position::OnRoute {
            route: RouteId::new("ab"),
            from: LocationId::new("b"),
            to: LocationId::new("a"),
            departed_at: GameTime(0),
        };
        assert_eq!(
            map.point_at(&reverse, GameTime(15 * 60)),
            Some(MapPoint { x: 5.0, y: 0.0 })
        );
        let wrong = Position::OnRoute {
            route: RouteId::new("ab"),
            from: LocationId::new("a"),
            to: LocationId::new("c"),
            departed_at: GameTime(0),
        };
        assert_eq!(map.point_at(&wrong, GameTime(0)), None);
    }

    #[test]
    fn point_at_node_is_the_node_point() {
        let at = Position::AtNode {
            location: LocationId::new("c"),
        };
        assert_eq!(
            line_map().point_at(&at, GameTime(0)),
            Some(MapPoint { x: 20.0, y: 0.0 })
        );
    }
}
