//! 전술 진형 `set_formation` (design/28, D-050~D-052·D-085·D-086): 검증·저장·스냅샷·전투 입력.
//!
//! 진형은 캐릭터별로 영구 저장하고 전체 교체다. 편성(플레이어 + 부대)에 없는 유닛은 거절하고, 편성에 있지만
//! 지금 전투에 나갈 수 없는 유닛(부상·사기 20 미만)의 칸은 저장해 두었다가 전투 시작 때 건너뛴다.

use living_world_domain::EntityId;
use living_world_domain::unit::FormationCell;
use living_world_protocol::{
    ActionRequest, ErrorCode, EventBody, FormationGrid, FormationView, StateChangeCause,
};
use living_world_rules::battle::constants::{FORMATION_CELL, FORMATION_COLS, FORMATION_ROWS};
use living_world_rules::battle::{BattleConfig, allowed_cells, validate_formation};

use super::change::{Change, Rejection};
use super::narration;
use crate::world::types::WorldState;

/// `set_formation`: 전체 교체. 빈 `cells` 는 해제. 하나라도 틀리면 `INVALID_ACTION` 이고 아무것도 바꾸지 않는다.
pub(super) fn set(state: &WorldState, request: &ActionRequest) -> Result<Change, Rejection> {
    let cells = request
        .formation
        .as_ref()
        .map(|formation| formation.cells.clone())
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "formation(진형)이 필요하다"))?;
    if let Some(stranger) = cells.iter().find(|cell| !is_member(state, cell.unit_id)) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            format!("편성에 없는 유닛이다: {}", stranger.unit_id.0),
        ));
    }
    validate_formation(&BattleConfig::default(), &cells)
        .map_err(|error| Rejection::new(ErrorCode::InvalidAction, error.to_string()))?;
    let count = u32::try_from(cells.len()).unwrap_or(u32::MAX);
    let mut change = Change::instant(
        state.character.position.clone(),
        narration::formation_set(count),
        EventBody::StateChanged {
            cause: StateChangeCause::FormationSet { cells: count },
        },
    );
    change.formation = Some(cells);
    Ok(change)
}

/// 스냅샷 `formation`: 격자 정의와 저장된 칸 (편성 밖 유닛의 남은 항목은 뺀다).
pub(super) fn view(state: &WorldState) -> FormationView {
    FormationView {
        grid: FormationGrid {
            cols: FORMATION_COLS,
            rows: FORMATION_ROWS,
            cell: FORMATION_CELL,
            allowed: allowed_cells(&BattleConfig::default()),
        },
        cells: members_only(state, &state.formation),
    }
}

/// 편성에서 빠진 유닛의 항목을 저장본에서 버린다 (방생·교체 뒤).
pub(super) fn prune(state: &mut WorldState) {
    let kept = members_only(state, &state.formation);
    state.formation = kept;
}

/// 전투 시작 입력: 이번 전투에 나가는 아군(`ready`)의 칸만. 저장본이 지금 규칙에 맞지 않으면 쓰지 않는다
/// (옛 저장본 보호: 전투를 못 여는 것보다 자동 배치가 낫다).
pub(super) fn for_battle(state: &WorldState, ready: &[EntityId]) -> Vec<FormationCell> {
    let cells: Vec<FormationCell> = state
        .formation
        .iter()
        .filter(|cell| ready.contains(&cell.unit_id))
        .copied()
        .collect();
    match validate_formation(&BattleConfig::default(), &cells) {
        Ok(()) => cells,
        Err(_) => Vec::new(),
    }
}

fn is_member(state: &WorldState, id: EntityId) -> bool {
    id == state.character.id || state.army.contains(id)
}

fn members_only(state: &WorldState, cells: &[FormationCell]) -> Vec<FormationCell> {
    cells
        .iter()
        .filter(|cell| is_member(state, cell.unit_id))
        .copied()
        .collect()
}
