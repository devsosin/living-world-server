//! 보류 중인 포획 개체에 대한 명령: 편입·방생·교체.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed, Unit};

use super::enlist::enlist;
use super::errors::ArmyCommandError;
use super::release::replace;

/// 보류 개체를 편입한다. 슬롯이 없으면 `Full`(보류 상태는 그대로).
pub fn enlist_pending(
    army: &Army,
    pending: &PendingTamed,
    id: EntityId,
) -> Result<(Army, PendingTamed), ArmyCommandError> {
    let (rest, unit) = take(pending, id)?;
    Ok((enlist(army, unit)?, rest))
}

/// 보류 개체를 방생한다 (슬롯이 가득 찬 채 편입을 포기). 새 보류 목록과 방생된 유닛을 돌려준다.
pub fn release_pending(
    pending: &PendingTamed,
    id: EntityId,
) -> Result<(PendingTamed, Unit), ArmyCommandError> {
    let (rest, unit) = take(pending, id)?;
    Ok((rest, unit))
}

/// 부대 유닛 `release_id` 를 방생하고 보류 개체 `pending_id` 를 편입한다.
/// 새 부대·보류 목록·방생된 유닛을 돌려준다.
pub fn replace_with_pending(
    army: &Army,
    pending: &PendingTamed,
    pending_id: EntityId,
    release_id: EntityId,
) -> Result<(Army, PendingTamed, Unit), ArmyCommandError> {
    let (rest, unit) = take(pending, pending_id)?;
    let (next, released) = replace(army, release_id, unit)?;
    Ok((next, rest, released))
}

fn take(pending: &PendingTamed, id: EntityId) -> Result<(PendingTamed, Unit), ArmyCommandError> {
    let mut rest = pending.clone();
    let unit = rest.take(id).ok_or(ArmyCommandError::NotPending(id))?;
    Ok((rest, unit))
}
