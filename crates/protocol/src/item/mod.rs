//! 아이템·가방·장비 계약 (design/15 "PHASE 2 계약 초안", design/20).
//!
//! 아이템 정의는 스냅샷 `catalog.items[]` 에 한 번 싣고 가방·장비·상점은 ID 로 가리킨다.

mod convert;
mod def;
mod view;

pub use def::{EquipSlot, ItemDef, ItemKind, ItemRarity, ItemSource, WeaponType};
pub use view::{EquipmentView, InventoryView, PendingLoot};

#[cfg(test)]
mod tests;
