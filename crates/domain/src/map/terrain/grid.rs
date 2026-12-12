//! 지형 격자: 칸마다 지형 하나, 좌표 → 칸 변환.

use serde::{Deserialize, Serialize};

use super::constants::MAP_SIZE;
use super::spec::TerrainSpec;
use super::types::Terrain;
use crate::map::types::MapPoint;

/// 정사각 지형 격자 (행 우선). JSON 에는 사각형 목록(`TerrainSpec`)으로 실린다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "TerrainSpec", into = "TerrainSpec")]
pub struct TerrainGrid {
    size: u32,
    cells: Vec<Terrain>,
}

impl TerrainGrid {
    /// 전부 `terrain` 인 `size`×`size` 격자.
    pub fn filled(size: u32, terrain: Terrain) -> TerrainGrid {
        TerrainGrid {
            size,
            cells: vec![terrain; (size * size) as usize],
        }
    }

    /// 지도 전체가 평지인 기본 격자.
    pub fn plain() -> TerrainGrid {
        TerrainGrid::filled(MAP_SIZE, Terrain::Plain)
    }

    /// 한 변의 칸 수 (= 좌표 상한, km).
    pub fn size(&self) -> u32 {
        self.size
    }

    /// 칸 `(cx, cy)` 의 지형. 격자 밖이면 `None`.
    pub fn get(&self, cx: u32, cy: u32) -> Option<Terrain> {
        (cx < self.size && cy < self.size).then(|| self.cells[(cy * self.size + cx) as usize])
    }

    /// 칸 `(cx, cy)` 를 칠한다. 격자 밖이면 무시한다.
    pub fn set(&mut self, cx: u32, cy: u32, terrain: Terrain) {
        if cx < self.size && cy < self.size {
            self.cells[(cy * self.size + cx) as usize] = terrain;
        }
    }

    /// 좌표가 속한 칸. 좌표 범위(0~size) 밖이면 `None`, 상한 경계(size)는 마지막 칸.
    pub fn cell_of(&self, point: MapPoint) -> Option<(u32, u32)> {
        let limit = f64::from(self.size);
        let inside = (0.0..=limit).contains(&point.x) && (0.0..=limit).contains(&point.y);
        inside.then(|| {
            let last = self.size - 1;
            ((point.x as u32).min(last), (point.y as u32).min(last))
        })
    }

    /// 좌표의 지형. 범위 밖이면 `None`.
    pub fn terrain_at(&self, point: MapPoint) -> Option<Terrain> {
        let (cx, cy) = self.cell_of(point)?;
        self.get(cx, cy)
    }
}

impl Default for TerrainGrid {
    fn default() -> TerrainGrid {
        TerrainGrid::plain()
    }
}
