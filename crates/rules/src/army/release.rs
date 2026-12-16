//! 방생·교체.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, Unit, UnitKind};

use super::enlist::enlist;
use super::errors::ArmyCommandError;

/// 부대 유닛을 방생한다. 새 부대와 방생된 유닛을 돌려준다 (영속 기록은 PHASE 0 에서 남기지 않는다).
///
/// # Errors
/// 부대에 없는 ID 면 `NotInArmy`.
pub fn release(army: &Army, unit_id: EntityId) -> Result<(Army, Unit), ArmyCommandError> {
    let mut next = army.clone();
    let released = next
        .remove(unit_id)
        .ok_or(ArmyCommandError::NotInArmy(unit_id))?;
    Ok((next, released))
}

/// `release_id` 를 방생하고 `unit` 을 그 자리에 편입한다. 둘 다 성공할 때만 새 부대를 돌려준다.
///
/// # Errors
/// 방생 대상이 없으면 `NotInArmy`, 편입 유닛 ID 가 이미 있으면 `DuplicateUnit`.
pub fn replace(
    army: &Army,
    release_id: EntityId,
    unit: Unit,
) -> Result<(Army, Unit), ArmyCommandError> {
    let (freed, released) = release(army, release_id)?;
    Ok((enlist(&freed, unit)?, released))
}

/// 용병을 해고한다: 슬롯이 비고 계약금은 돌려주지 않는다. 포획 몬스터·사병은 해고가 아니라 방생한다.
///
/// # Errors
/// 부대에 없으면 `NotInArmy`, 용병이 아니면 `NotMercenary`.
pub fn dismiss(army: &Army, unit_id: EntityId) -> Result<(Army, Unit), ArmyCommandError> {
    let unit = army
        .get(unit_id)
        .ok_or(ArmyCommandError::NotInArmy(unit_id))?;
    if unit.kind != UnitKind::Mercenary {
        return Err(ArmyCommandError::NotMercenary(unit_id));
    }
    release(army, unit_id)
}
