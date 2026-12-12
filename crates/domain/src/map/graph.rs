//! 노드·간선 그래프와 조회.

use serde::{Deserialize, Serialize};

use super::terrain::TerrainGrid;
use super::types::{Location, Region, Route};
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
}
