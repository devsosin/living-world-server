//! 지형 격자의 JSON 형태: 기본 지형 + 사각형 목록 (불러올 때 격자로 칠한다, 뒤 항목이 앞을 덮는다).

use serde::{Deserialize, Serialize};

use super::constants::MAX_GRID_SIZE;
use super::grid::TerrainGrid;
use super::types::{CellRect, Terrain};
use crate::map::errors::MapError;

/// 직렬화 형태. 저장할 때는 가로 줄 단위 연속 구간(run)으로 줄여 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainSpec {
    pub size: u32,
    pub base: Terrain,
    pub rects: Vec<TerrainRect>,
}

impl From<TerrainGrid> for TerrainSpec {
    fn from(grid: TerrainGrid) -> TerrainSpec {
        let mut rects = Vec::new();
        for cy in 0..grid.size() {
            let mut cx = 0;
            while cx < grid.size() {
                let terrain = grid.get(cx, cy).unwrap_or(Terrain::Plain);
                let start = cx;
                while cx < grid.size() && grid.get(cx, cy) == Some(terrain) {
                    cx += 1;
                }
                if terrain != Terrain::Plain {
                    rects.push(TerrainRect {
                        terrain,
                        area: CellRect {
                            x: [start, cx - 1],
                            y: [cy, cy],
                        },
                    });
                }
            }
        }
        TerrainSpec {
            size: grid.size(),
            base: Terrain::Plain,
            rects,
        }
    }
}

/// 한 지형으로 칠할 사각형.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainRect {
    pub terrain: Terrain,
    #[serde(flatten)]
    pub area: CellRect,
}

impl TryFrom<TerrainSpec> for TerrainGrid {
    type Error = MapError;

    fn try_from(spec: TerrainSpec) -> Result<TerrainGrid, MapError> {
        if spec.size == 0 || spec.size > MAX_GRID_SIZE {
            return Err(MapError::TerrainSize(spec.size));
        }
        let mut grid = TerrainGrid::filled(spec.size, spec.base);
        for (index, rect) in spec.rects.iter().enumerate() {
            if !rect.area.fits(spec.size) {
                return Err(MapError::TerrainRect(index));
            }
            for cy in rect.area.y[0]..=rect.area.y[1] {
                for cx in rect.area.x[0]..=rect.area.x[1] {
                    grid.set(cx, cy, rect.terrain);
                }
            }
        }
        Ok(grid)
    }
}
