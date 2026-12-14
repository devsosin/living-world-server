//! `claim_loot`: 보류 전리품을 가방 빈 칸만큼 가져온다.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{Inventory, Item, PendingLoot};
use thiserror::Error;

use super::deposit::deposit;

/// 수령 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimOutcome {
    pub item: ItemId,
    /// 가방에 들어간 수량.
    pub claimed: u32,
    /// 아직 보류에 남은 수량 (0 이면 그 항목은 사라졌다).
    pub remaining: u32,
}

/// 수령 거절 사유. 거절되면 가방·보류는 그대로다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClaimError {
    /// 보류에 그 아이템이 없다 (`ITEM_NOT_FOUND`).
    #[error("보류 전리품에 없는 아이템: {0:?}")]
    NotPending(ItemId),
    /// 가방에 한 개도 넣을 칸이 없다 (`BAG_FULL`).
    #[error("가방에 빈 칸이 없다")]
    BagFull,
}

/// 보류 항목 하나를 가능한 만큼 가방으로 옮긴다 (일부만 들어가도 성공, 나머지는 보류에 남는다).
///
/// # Errors
/// 보류에 없거나, 가방에 한 개도 들어가지 않으면 `ClaimError`.
pub fn claim(
    inventory: &mut Inventory,
    pending: &mut Vec<PendingLoot>,
    catalog: &[Item],
    item: &ItemId,
) -> Result<ClaimOutcome, ClaimError> {
    let index = pending
        .iter()
        .position(|loot| &loot.item == item)
        .ok_or_else(|| ClaimError::NotPending(item.clone()))?;
    let deposited = deposit(inventory, catalog, item, pending[index].count);
    if deposited.added == 0 {
        return Err(ClaimError::BagFull);
    }
    pending[index].count = deposited.overflow;
    if deposited.overflow == 0 {
        pending.remove(index);
    }
    Ok(ClaimOutcome {
        item: item.clone(),
        claimed: deposited.added,
        remaining: deposited.overflow,
    })
}
