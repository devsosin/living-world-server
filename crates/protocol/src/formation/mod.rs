//! 전술 진형 계약: `set_formation` 본문과 스냅샷 `formation` (design/28, design/15, D-050·D-051·D-085·D-086).

use living_world_domain::unit::{FormationCell, GridCell};
use serde::{Deserialize, Serialize};

/// `set_formation` 본문(`ActionRequest.formation`): 칸 전체 교체. 빈 `cells` 는 진형 해제(자동 배치).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationRequest {
    pub cells: Vec<FormationCell>,
}

/// 스냅샷 `formation`: 격자 정의와 현재 저장된 칸. 진형이 없으면 `cells` 는 빈 배열이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationView {
    pub grid: FormationGrid,
    /// 저장된 칸. 편성에서 빠졌거나 지금 전투에 나갈 수 없는 유닛의 항목이 남아 있을 수 있다 (클라이언트는 무시한다).
    pub cells: Vec<FormationCell>,
}

/// 격자 크기와 놓을 수 있는 칸. 클라이언트는 이 값만 믿고 숫자를 하드코딩하지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationGrid {
    pub cols: u32,
    pub rows: u32,
    /// 한 칸의 한 변 (전투 필드 단위).
    pub cell: u32,
    pub allowed: Vec<GridCell>,
}

#[cfg(test)]
mod tests;
