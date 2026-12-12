//! 지점의 조우 위험도와 조우 테이블: 도로 위는 경로 위험도, 도로 밖은 그 지점이 속한 지역 위험도
//! (지형별 가중 없음, design/04 "이동 중 조우").

use living_world_domain::ids::EncounterTableId;
use living_world_domain::map::{GameMap, MapPoint};

use super::pathing::road_route_at;

/// 지점의 위험도 (0 안전 ~ 5). 도로 위면 그 경로의 위험도, 아니면 속한 지역의 위험도.
pub fn danger_at(map: &GameMap, point: MapPoint) -> u8 {
    if let Some(route) = road_route_at(map, point) {
        return route.danger;
    }
    map.region_at(point).map_or(0, |region| region.danger)
}

/// 지점에서 조우가 일어나면 쓸 테이블: 같은 지역에서 조우 테이블이 있는 가장 가까운 장소의 것,
/// 지역에 없으면 지도 전체에서 가장 가까운 것. 어디에도 없으면 `None`.
pub fn encounter_table_at(map: &GameMap, point: MapPoint) -> Option<EncounterTableId> {
    let region = map.region_at(point).map(|region| &region.id);
    let nearest = |same_region: bool| {
        map.locations
            .iter()
            .filter(|location| location.encounter_table.is_some())
            .filter(|location| !same_region || Some(&location.region) == region)
            .min_by(|a, b| point.distance(a.point).total_cmp(&point.distance(b.point)))
    };
    nearest(true)
        .or_else(|| nearest(false))
        .and_then(|location| location.encounter_table.clone())
}
