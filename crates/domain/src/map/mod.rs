//! 지도: 지역·장소·경로(도로)와 노드·간선 그래프, 지형 격자. 노선 이동은 그래프로, 자유 이동은 좌표·지형으로 판정한다.

mod bearing;
mod errors;
mod graph;
mod region_at;
mod terrain;
mod types;
mod validate;

pub use bearing::Bearing;
pub use errors::MapError;
pub use graph::GameMap;
pub use terrain::{
    BattleTerrain, CellRect, MAP_SIZE, MAX_GRID_SIZE, Terrain, TerrainGrid, TerrainRect,
    TerrainSpec,
};
pub use types::{Location, LocationKind, MapPoint, Region, Route};

#[cfg(test)]
mod tests;
