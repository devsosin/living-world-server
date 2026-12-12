//! 편입.

use living_world_domain::unit::{Army, ArmyError, Unit};

use super::errors::{ArmyCommandError, ReplaceCandidate};

/// 유닛을 부대에 편입한 새 부대를 돌려준다. 슬롯은 유닛당 1칸, 상한은 `Army::capacity()`.
///
/// # Errors
/// 이미 있는 ID 면 `DuplicateUnit`, 슬롯이 가득 차면 `Full`(유닛과 교체 후보 포함).
pub fn enlist(army: &Army, unit: Unit) -> Result<Army, ArmyCommandError> {
    let mut next = army.clone();
    match next.try_add(unit) {
        Ok(()) => Ok(next),
        Err(ArmyError::DuplicateUnit(id)) => Err(ArmyCommandError::DuplicateUnit(id)),
        Err(ArmyError::Full(unit)) => Err(ArmyCommandError::Full {
            unit,
            candidates: ReplaceCandidate::all(army),
        }),
    }
}
