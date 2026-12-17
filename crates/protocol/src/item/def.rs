//! 아이템 정의와 분류.

use living_world_domain::attributes::Attributes;
use living_world_domain::ids::ItemId;
use serde::{Deserialize, Serialize};

/// 아이템 종류 (D-027). 도메인의 `ItemKind` 에 장비가 더해진 와이어 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Consumable,
    Material,
    Equipment,
}

/// 장비 칸 종류. 장신구는 두 칸이라 요청의 `slot`(`EquipSlot`)으로 칸을 가린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot {
    Weapon,
    Armor,
    #[serde(rename = "accessory_1")]
    Accessory1,
    #[serde(rename = "accessory_2")]
    Accessory2,
}

/// 무기 계열 (D-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponType {
    Sword,
    Staff,
    Dagger,
    Bow,
}

/// 장비 등급.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemRarity {
    Common,
    Uncommon,
    Rare,
}

/// 아이템을 얻은 경위 (`item_gained.source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSource {
    Battle,
    DungeonRoom,
    Shop,
    Claim,
    /// 의뢰 보상.
    Quest,
}

/// 스냅샷 `catalog.items[]` 항목.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: ItemId,
    pub name: String,
    pub kind: ItemKind,
    /// 장비만. 장신구는 `accessory_1` 로 적고 두 칸 중 어디든 낄 수 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<EquipSlot>,
    /// 무기만 (D-038 계열 숙련).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_type: Option<WeaponType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<ItemRarity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_level: Option<u32>,
    /// 장비 능력치 가산(전부 0 이상).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<Attributes>,
    /// 기준가(상점 매입은 이 값의 `sell_rate`).
    pub value: u32,
    /// 전투 밖에서 `use_item` 으로 쓸 수 있는가. 생략하면 `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub usable: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}
