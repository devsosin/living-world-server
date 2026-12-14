//! 아이템 정의, 가방, 장비 (design/20, D-026·D-027). 포획 도구는 없다 (테이밍, DOC-1).

mod constants;
mod drops;
mod equipment;
mod inventory;
mod shop;
mod types;
mod validate;

pub use constants::{
    CONSUMABLE_STACK_CAP, DEFAULT_BAG_CAPACITY, EQUIPMENT_STACK_CAP, MATERIAL_STACK_CAP,
};
pub use drops::{DropEntry, DropTable, PENDING_LOOT_LIMIT, PendingLoot};
pub use equipment::Equipment;
pub use inventory::{Inventory, InventoryError};
pub use shop::{Shop, ShopEntry};
pub use types::{
    EquipSlot, Item, ItemEffect, ItemKind, ItemRarity, ItemSlot, ItemStack, StatBonus, WeaponType,
};
pub use validate::ItemDataError;

#[cfg(test)]
mod tests;
