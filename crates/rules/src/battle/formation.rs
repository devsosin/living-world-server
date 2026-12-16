//! 전술 진형: 격자 칸 → 시작 위치, 허용 칸 검증 (design/28, D-050·D-051·D-052).
//!
//! 필드(48×32)를 12×8 정사각 칸(4 단위)으로 나눈다. 칸 `(col, row)` 의 중심은 `(4·col + 2, 4·row + 2)`.
//! 놓을 수 있는 칸은 `col` 0~4 중 칸 중심이 경계 여백(`FORMATION_EDGE_MARGIN`) 밖인 칸이다 (`col` 1~4 × `row` 1~6, 24칸).

use std::collections::{HashMap, HashSet};

use living_world_domain::EntityId;
use living_world_domain::unit::{FormationCell, GridCell};
use thiserror::Error;

use super::config::BattleConfig;
use super::constants::{
    FORMATION_CELL, FORMATION_COLS, FORMATION_EDGE_MARGIN, FORMATION_MAX_COL, FORMATION_ROWS,
};
use super::geometry::Vec2;

/// 진형 검증·배치 오류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FormationError {
    #[error("열 {col} 행 {row} 칸에는 놓을 수 없다")]
    NotAllowed { col: u32, row: u32 },
    #[error("열 {col} 행 {row} 칸에 유닛이 둘 이상이다")]
    DuplicateCell { col: u32, row: u32 },
    #[error("유닛 {} 이(가) 둘 이상의 칸에 있다", .0.0)]
    DuplicateUnit(EntityId),
    #[error("남은 허용 칸이 모자라 모든 유닛을 놓을 수 없다")]
    NoRoom,
}

/// 칸 중심의 전투 맵 좌표.
pub fn cell_center(cell: GridCell) -> Vec2 {
    let size = f64::from(FORMATION_CELL);
    Vec2::new(
        size * f64::from(cell.col) + size / 2.0,
        size * f64::from(cell.row) + size / 2.0,
    )
}

/// 놓을 수 있는 칸 전부. `col` 오름차순, 같은 열에서는 `row` 오름차순 (자동 채우기 순서와 같다).
pub fn allowed_cells(config: &BattleConfig) -> Vec<GridCell> {
    (0..=FORMATION_MAX_COL.min(FORMATION_COLS - 1))
        .flat_map(|col| (0..FORMATION_ROWS).map(move |row| GridCell { col, row }))
        .filter(|cell| !in_edge_margin(config, cell_center(*cell)))
        .collect()
}

/// 맵 경계에서 `FORMATION_EDGE_MARGIN` 안쪽(경계 포함)인지.
fn in_edge_margin(config: &BattleConfig, p: Vec2) -> bool {
    p.x <= FORMATION_EDGE_MARGIN
        || p.y <= FORMATION_EDGE_MARGIN
        || p.x >= config.map_width - FORMATION_EDGE_MARGIN
        || p.y >= config.map_height - FORMATION_EDGE_MARGIN
}

/// 입력 칸이 모두 허용 칸이고 칸·유닛이 겹치지 않는지 본다. 부분 적용은 없다.
pub fn validate_formation(
    config: &BattleConfig,
    cells: &[FormationCell],
) -> Result<(), FormationError> {
    let allowed: HashSet<GridCell> = allowed_cells(config).into_iter().collect();
    let mut used_cells = HashSet::new();
    let mut used_units = HashSet::new();
    for cell in cells {
        let at = GridCell {
            col: cell.col,
            row: cell.row,
        };
        if !allowed.contains(&at) {
            return Err(FormationError::NotAllowed {
                col: cell.col,
                row: cell.row,
            });
        }
        if !used_cells.insert(at) {
            return Err(FormationError::DuplicateCell {
                col: cell.col,
                row: cell.row,
            });
        }
        if !used_units.insert(cell.unit_id.0) {
            return Err(FormationError::DuplicateUnit(cell.unit_id));
        }
    }
    Ok(())
}

/// 아군 유닛(`allied`, 참가 순서)의 시작 위치. 진형에 있는 유닛은 칸 중심, 없는 유닛은 남은 허용 칸을
/// `col` 1→4, 각 열 위→아래 순으로 채운다. 아군이 아닌 ID 의 항목은 쓰지 않고, 쓸 항목이 하나도 없으면
/// 빈 결과(옛 자동 배치)다.
pub fn place_allied(
    config: &BattleConfig,
    allied: &[EntityId],
    cells: &[FormationCell],
) -> Result<HashMap<EntityId, Vec2>, FormationError> {
    let relevant: Vec<FormationCell> = cells
        .iter()
        .filter(|cell| allied.contains(&cell.unit_id))
        .copied()
        .collect();
    if relevant.is_empty() {
        return Ok(HashMap::new());
    }
    validate_formation(config, &relevant)?;
    let mut positions: HashMap<EntityId, Vec2> = relevant
        .iter()
        .map(|cell| {
            let at = GridCell {
                col: cell.col,
                row: cell.row,
            };
            (cell.unit_id, cell_center(at))
        })
        .collect();
    let taken: HashSet<GridCell> = relevant
        .iter()
        .map(|cell| GridCell {
            col: cell.col,
            row: cell.row,
        })
        .collect();
    let mut free = allowed_cells(config)
        .into_iter()
        .filter(|cell| !taken.contains(cell));
    let unplaced: Vec<EntityId> = allied
        .iter()
        .filter(|id| !positions.contains_key(id))
        .copied()
        .collect();
    for id in unplaced {
        let cell = free.next().ok_or(FormationError::NoRoom)?;
        positions.insert(id, cell_center(cell));
    }
    Ok(positions)
}
