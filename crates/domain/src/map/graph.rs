//! 노드·간선 그래프와 조회.

use serde::{Deserialize, Serialize};

use super::terrain::TerrainGrid;
use super::types::{Location, MapPoint, Region, Route};
use crate::ids::{LocationId, RouteId};

/// 노드·간선 그래프로 된 정적 지도.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameMap {
    pub regions: Vec<Region>,
    pub locations: Vec<Location>,
    pub routes: Vec<Route>,
    /// 지형 격자. 경로(Route)는 그 위에 놓인 도로다.
    #[serde(default)]
    pub terrain: TerrainGrid,
}

impl GameMap {
    /// ID 로 장소를 찾는다.
    pub fn location(&self, id: &LocationId) -> Option<&Location> {
        self.locations.iter().find(|location| &location.id == id)
    }

    /// `point` 에서 가장 가까운 장소와 그 직선 거리 (km). 장소가 없으면 `None`.
    pub fn nearest_location(&self, point: MapPoint) -> Option<(&Location, f64)> {
        self.locations
            .iter()
            .map(|location| (location, location.point.distance(point)))
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    /// ID 로 경로를 찾는다.
    pub fn route(&self, id: &RouteId) -> Option<&Route> {
        self.routes.iter().find(|route| &route.id == id)
    }

    /// 경로(도로)의 길이 (km): 양 끝 장소 좌표 사이 직선 거리. 끝 장소가 지도에 없으면 `None`.
    pub fn route_length_km(&self, route: &Route) -> Option<f64> {
        let a = self.location(&route.a)?;
        let b = self.location(&route.b)?;
        Some(a.point.distance(b.point))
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
}
