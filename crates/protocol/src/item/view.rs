//! 캐릭터에 붙는 가방·장비·보류 전리품 값.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{Inventory, ItemStack};
use serde::{Deserialize, Serialize};

use crate::version::EventSeq;

/// 가방. 기존 `stacks` 에 칸 수 `capacity` 가 더해진다 (D-026, 기본 24).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryView {
    /// 서버가 모르는 옛 저장본이면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
    pub stacks: Vec<ItemStack>,
}

impl InventoryView {
    /// 도메인 가방에 칸 수를 붙인다.
    pub fn new(inventory: &Inventory, capacity: Option<u32>) -> InventoryView {
        InventoryView {
            capacity,
            stacks: inventory.stacks.clone(),
        }
    }
}

/// 착용 중인 장비: 칸마다 아이템 ID 또는 `null`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentView {
    pub weapon: Option<ItemId>,
    pub armor: Option<ItemId>,
    pub accessory_1: Option<ItemId>,
    pub accessory_2: Option<ItemId>,
}

/// 가방이 가득 차 보류된 전리품 (최대 5묶음, `claim_loot` 로 가져온다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingLoot {
    pub item: ItemId,
    pub count: u32,
    /// 보류가 생긴 이벤트 순번.
    pub gained_seq: EventSeq,
}
