//! 지형 종류와 칸 사각형.

use serde::{Deserialize, Serialize};

/// 지형. 속도 배율은 `rules` 의 이동 수단이 정한다 (여기엔 수치가 없다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Terrain {
    Plain,
    Forest,
    Hills,
    Mountains,
    Swamp,
    /// 강·호수 (도로 다리가 아니면 걸어서 통행 불가).
    Water,
}

impl Terrain {
    /// 모든 지형 (속도 상한 계산 등에 쓴다).
    pub const ALL: [Terrain; 6] = [
        Terrain::Plain,
        Terrain::Forest,
        Terrain::Hills,
        Terrain::Mountains,
        Terrain::Swamp,
        Terrain::Water,
    ];
}

/// 칸 인덱스 닫힌 구간 사각형: `x`·`y` 는 `[처음, 끝]` 칸 (양 끝 포함).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellRect {
    pub x: [u32; 2],
    pub y: [u32; 2],
}

impl CellRect {
    /// 칸 `(cx, cy)` 가 사각형 안인가.
    pub fn contains(&self, cx: u32, cy: u32) -> bool {
        (self.x[0]..=self.x[1]).contains(&cx) && (self.y[0]..=self.y[1]).contains(&cy)
    }

    /// 순서가 맞고 `size`×`size` 격자 안인가.
    pub fn fits(&self, size: u32) -> bool {
        self.x[0] <= self.x[1] && self.y[0] <= self.y[1] && self.x[1] < size && self.y[1] < size
    }
}
