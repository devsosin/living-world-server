//! 지형 격자: 지형 종류, 칸 사각형, 격자와 JSON 형태.

mod constants;
mod grid;
mod spec;
mod types;

pub use constants::{MAP_SIZE, MAX_GRID_SIZE};
pub use grid::TerrainGrid;
pub use spec::{TerrainRect, TerrainSpec};
pub use types::{BattleTerrain, CellRect, Terrain};

#[cfg(test)]
mod tests;
