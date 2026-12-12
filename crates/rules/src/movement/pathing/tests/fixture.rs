//! 테스트용 지도: 평지 100×100 위에 사각형 지형과 도로를 얹는다.

use living_world_domain::ids::{LocationId, RegionId, RouteId};
use living_world_domain::map::{
    CellRect, GameMap, Location, LocationKind, MapPoint, Region, Route, Terrain, TerrainGrid,
};

/// 평지 지도. `roads` 는 (이름, 끝 a, 끝 b, 차단 여부), 노드는 끝 좌표마다 만든다.
pub struct MapBuilder {
    map: GameMap,
}

impl MapBuilder {
    pub fn new() -> MapBuilder {
        MapBuilder {
            map: GameMap {
                regions: vec![Region {
                    id: RegionId::new("r"),
                    name: "r".to_string(),
                    danger: 1,
                    contested: false,
                    area: vec![],
                }],
                locations: vec![],
                routes: vec![],
                terrain: TerrainGrid::plain(),
            },
        }
    }

    /// 사각형(칸 인덱스, 양 끝 포함)을 칠한다.
    pub fn paint(mut self, terrain: Terrain, x: [u32; 2], y: [u32; 2]) -> MapBuilder {
        let area = CellRect { x, y };
        for cy in area.y[0]..=area.y[1] {
            for cx in area.x[0]..=area.x[1] {
                self.map.terrain.set(cx, cy, terrain);
            }
        }
        self
    }

    /// 두 지점을 잇는 도로 (끝마다 노드를 만든다).
    pub fn road(mut self, a: MapPoint, b: MapPoint, blocked: bool) -> MapBuilder {
        let id = format!("n{}", self.map.locations.len());
        let other = format!("n{}", self.map.locations.len() + 1);
        self.map.locations.push(node(&id, a));
        self.map.locations.push(node(&other, b));
        self.map.routes.push(Route {
            id: RouteId::new(format!("road_{id}")),
            a: LocationId::new(&id),
            b: LocationId::new(&other),
            distance_km: 1,
            duration_minutes: 1,
            danger: 1,
            blocked,
        });
        self
    }

    pub fn build(self) -> GameMap {
        self.map
    }
}

fn node(id: &str, at: MapPoint) -> Location {
    Location {
        id: LocationId::new(id),
        name: id.to_string(),
        region: RegionId::new("r"),
        kind: LocationKind::Wilderness,
        danger: 1,
        encounter_table: None,
        point: at,
    }
}

pub fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}
