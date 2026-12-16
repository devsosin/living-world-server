//! 아이템 정의와 분류.

use serde::{Deserialize, Serialize};

use super::constants::{CONSUMABLE_STACK_CAP, EQUIPMENT_STACK_CAP, MATERIAL_STACK_CAP};
use crate::attributes::Attributes;
use crate::ids::ItemId;

/// 아이템의 성격.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// 사용하면 소모되는 아이템.
    Consumable,
    /// 전리품·재료. 판매 전용.
    Material,
    /// 착용하는 장비.
    Equipment,
}

impl ItemKind {
    /// 한 칸에 쌓을 수 있는 최대 수.
    pub fn stack_cap(self) -> u32 {
        match self {
            ItemKind::Consumable => CONSUMABLE_STACK_CAP,
            ItemKind::Material => MATERIAL_STACK_CAP,
            ItemKind::Equipment => EQUIPMENT_STACK_CAP,
        }
    }
}

/// 장비 정의의 칸 종류. 장신구는 두 칸 중 아무 데나 낄 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSlot {
    Weapon,
    Armor,
    Accessory,
}

/// 착용 칸 4개 (`weapon`, `armor`, 장신구 2칸).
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

impl EquipSlot {
    /// 이 칸에 들어갈 수 있는 정의 칸 종류.
    pub fn item_slot(self) -> ItemSlot {
        match self {
            EquipSlot::Weapon => ItemSlot::Weapon,
            EquipSlot::Armor => ItemSlot::Armor,
            EquipSlot::Accessory1 | EquipSlot::Accessory2 => ItemSlot::Accessory,
        }
    }
}

/// 무기 계열 (D-038, 무기 숙련의 계열). 직업과 무관하다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponType {
    Sword,
    Staff,
    Dagger,
    Bow,
}

/// 장비 등급. 희귀는 던전 보스·보물 방 확정 드롭 전용이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemRarity {
    Common,
    Uncommon,
    Rare,
}

/// 장비 능력치 가산. `Attributes` 와 같은 항목이고 JSON 에서 생략한 항목은 0 이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatBonus {
    #[serde(default)]
    pub max_hp: u32,
    #[serde(default)]
    pub max_mp: u32,
    #[serde(default)]
    pub attack: u32,
    #[serde(default)]
    pub defense: u32,
    #[serde(default)]
    pub accuracy: u32,
    #[serde(default)]
    pub evasion: u32,
}

impl StatBonus {
    /// 능력치 묶음으로.
    pub fn stats(self) -> Attributes {
        Attributes {
            max_hp: self.max_hp,
            max_mp: self.max_mp,
            attack: self.attack,
            defense: self.defense,
            accuracy: self.accuracy,
            evasion: self.evasion,
        }
    }
}

/// 소모품 효과: 회복·획득량 (전투 밖에서만 쓴다).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemEffect {
    #[serde(default)]
    pub hp: u32,
    #[serde(default)]
    pub mp: u32,
    #[serde(default)]
    pub food: u32,
}

/// 아이템 종류 정의. 같은 종류는 효과가 같고 개체 변이는 없다 (D-027 A).
///
/// 옛 정의(`id`·`name`·`kind` 만)도 그대로 읽힌다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub name: String,
    pub kind: ItemKind,
    /// 장비만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<ItemSlot>,
    /// 무기만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_type: Option<WeaponType>,
    /// 원거리 무기의 일반 공격 사거리 (정의 데이터만, 전투 규칙 확장은 별도, open-questions 125).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_range: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<ItemRarity>,
    /// 착용 레벨. 생략하면 1.
    #[serde(default = "default_required_level")]
    pub required_level: u32,
    /// 장비 능력치 가산 (전부 0 이상 정수, 생략한 항목은 0).
    #[serde(default)]
    pub bonus: StatBonus,
    /// 기준가 (상점 매입은 이 값의 비율).
    #[serde(default)]
    pub value: u32,
    /// 소모품만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<ItemEffect>,
}

impl Item {
    /// 전투 밖에서 `use_item` 으로 쓸 수 있는가.
    pub fn usable(&self) -> bool {
        self.kind == ItemKind::Consumable && self.effect.is_some()
    }
}

/// 같은 종류 아이템 묶음.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u32,
}

fn default_required_level() -> u32 {
    1
}
