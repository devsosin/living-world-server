//! 전투 배경 (design/25 "전투 필드 배경"): 전투 위치의 지형·장소 종류·던전 여부에서 배경 키를 고른다.
//! 표시용 값이라 전투 규칙에는 영향이 없다. 우선순위: 던전 > 교역로 장소 근처 > 물가 > 칸 지형.

use living_world_domain::map::{BattleTerrain, GameMap, LocationKind, MapPoint, Terrain};

use super::constants::TRADE_ROAD_KM;

/// 전투 배경: 던전 방이면 `Dungeon`, 교역로 장소 `TRADE_ROAD_KM` 안이면 `TradeRoad`,
/// 아니면 칸 지형이다 (`Water` 칸이나, 물 칸과 상하좌우로 맞닿은 `Plain`·`Forest` 칸은 `Waterside`).
/// 좌표가 지형 격자 밖이면 `None`.
pub fn battle_terrain(map: &GameMap, point: MapPoint, dungeon: bool) -> Option<BattleTerrain> {
    if dungeon {
        return Some(BattleTerrain::Dungeon);
    }
    let near_road = map
        .locations
        .iter()
        .filter(|location| location.kind == LocationKind::TradeRoad)
        .any(|location| location.point.distance(point) <= TRADE_ROAD_KM);
    if near_road {
        return Some(BattleTerrain::TradeRoad);
    }
    let terrain = map.terrain.terrain_at(point)?;
    Some(match terrain {
        Terrain::Water => BattleTerrain::Waterside,
        Terrain::Plain if beside_water(map, point) => BattleTerrain::Waterside,
        Terrain::Forest if beside_water(map, point) => BattleTerrain::Waterside,
        Terrain::Plain => BattleTerrain::Plain,
        Terrain::Forest => BattleTerrain::Forest,
        Terrain::Hills => BattleTerrain::Hills,
        Terrain::Mountains => BattleTerrain::Mountains,
        Terrain::Swamp => BattleTerrain::Swamp,
    })
}

/// 칸의 상하좌우 이웃 중 물이 있는가.
fn beside_water(map: &GameMap, point: MapPoint) -> bool {
    let grid = &map.terrain;
    let Some((cx, cy)) = grid.cell_of(point) else {
        return false;
    };
    let neighbors = [
        cx.checked_sub(1).map(|x| (x, cy)),
        Some((cx + 1, cy)),
        cy.checked_sub(1).map(|y| (cx, y)),
        Some((cx, cy + 1)),
    ];
    neighbors
        .into_iter()
        .flatten()
        .any(|(x, y)| grid.get(x, y) == Some(Terrain::Water))
}
