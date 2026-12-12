//! 지점이 속한 지역: 도로 밖 조우 위험도에 쓴다.

use super::graph::GameMap;
use super::types::{MapPoint, Region};

impl GameMap {
    /// 지점이 속한 지역. 지역 `area` 가 먼저 맞는 것을 쓰고, 어디에도 없으면 가장 가까운 장소의 지역.
    pub fn region_at(&self, point: MapPoint) -> Option<&Region> {
        if let Some((cx, cy)) = self.terrain.cell_of(point)
            && let Some(region) = self
                .regions
                .iter()
                .find(|region| region.area.iter().any(|rect| rect.contains(cx, cy)))
        {
            return Some(region);
        }
        let nearest = self
            .locations
            .iter()
            .min_by(|a, b| point.distance(a.point).total_cmp(&point.distance(b.point)))?;
        self.regions
            .iter()
            .find(|region| region.id == nearest.region)
    }
}
