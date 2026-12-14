//! 가방에 넣기와 보류: 가방에 들어가는 만큼 넣고 나머지를 보류 목록으로 돌린다.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{Inventory, Item, ItemStack, PENDING_LOOT_LIMIT, PendingLoot};

/// 한 묶음을 가방에 넣은 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Deposited {
    /// 실제로 가방에 들어간 수량.
    pub added: u32,
    /// 칸이 없어 못 넣은 수량 (보류 대상).
    pub overflow: u32,
}

/// 들어가는 만큼 가방에 넣는다. 정의에 없는 아이템은 전부 `overflow` 가 아니라 무시한다(0, 0).
pub fn deposit(
    inventory: &mut Inventory,
    catalog: &[Item],
    item: &ItemId,
    count: u32,
) -> Deposited {
    let Some(def) = catalog.iter().find(|def| &def.id == item) else {
        return Deposited::default();
    };
    let added = count.min(inventory.room_for(def));
    if added > 0 {
        // `room_for` 가 보장한 만큼이라 실패하지 않는다.
        let _ = inventory.try_add(def, added);
    }
    Deposited {
        added,
        overflow: count - added,
    }
}

/// 보류 목록에 쌓는다. 같은 아이템은 합치고, 5묶음을 넘으면 가장 오래된 것부터 폐기해 돌려준다.
pub fn hold(pending: &mut Vec<PendingLoot>, item: &ItemId, count: u32, seq: u64) -> Vec<ItemStack> {
    if count == 0 {
        return Vec::new();
    }
    match pending.iter_mut().find(|loot| &loot.item == item) {
        Some(loot) => loot.count = loot.count.saturating_add(count),
        None => pending.push(PendingLoot {
            item: item.clone(),
            count,
            gained_seq: seq,
        }),
    }
    let mut discarded = Vec::new();
    while pending.len() > PENDING_LOOT_LIMIT {
        let oldest = pending.remove(0);
        discarded.push(ItemStack {
            item: oldest.item,
            count: oldest.count,
        });
    }
    discarded
}
