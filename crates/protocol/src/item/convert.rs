//! 도메인 아이템 값 ↔ 와이어 값.

use living_world_domain::item as domain;
use living_world_domain::item::Equipment;

use super::def::{EquipSlot, ItemDef, ItemKind, ItemRarity, WeaponType};
use super::view::EquipmentView;

impl From<domain::EquipSlot> for EquipSlot {
    fn from(slot: domain::EquipSlot) -> EquipSlot {
        match slot {
            domain::EquipSlot::Weapon => EquipSlot::Weapon,
            domain::EquipSlot::Armor => EquipSlot::Armor,
            domain::EquipSlot::Accessory1 => EquipSlot::Accessory1,
            domain::EquipSlot::Accessory2 => EquipSlot::Accessory2,
        }
    }
}

impl From<EquipSlot> for domain::EquipSlot {
    fn from(slot: EquipSlot) -> domain::EquipSlot {
        match slot {
            EquipSlot::Weapon => domain::EquipSlot::Weapon,
            EquipSlot::Armor => domain::EquipSlot::Armor,
            EquipSlot::Accessory1 => domain::EquipSlot::Accessory1,
            EquipSlot::Accessory2 => domain::EquipSlot::Accessory2,
        }
    }
}

impl From<domain::WeaponType> for WeaponType {
    fn from(weapon: domain::WeaponType) -> WeaponType {
        match weapon {
            domain::WeaponType::Sword => WeaponType::Sword,
            domain::WeaponType::Staff => WeaponType::Staff,
            domain::WeaponType::Dagger => WeaponType::Dagger,
            domain::WeaponType::Bow => WeaponType::Bow,
        }
    }
}

impl From<WeaponType> for domain::WeaponType {
    fn from(weapon: WeaponType) -> domain::WeaponType {
        match weapon {
            WeaponType::Sword => domain::WeaponType::Sword,
            WeaponType::Staff => domain::WeaponType::Staff,
            WeaponType::Dagger => domain::WeaponType::Dagger,
            WeaponType::Bow => domain::WeaponType::Bow,
        }
    }
}

impl From<domain::ItemKind> for ItemKind {
    fn from(kind: domain::ItemKind) -> ItemKind {
        match kind {
            domain::ItemKind::Consumable => ItemKind::Consumable,
            domain::ItemKind::Material => ItemKind::Material,
            domain::ItemKind::Equipment => ItemKind::Equipment,
        }
    }
}

impl From<domain::ItemRarity> for ItemRarity {
    fn from(rarity: domain::ItemRarity) -> ItemRarity {
        match rarity {
            domain::ItemRarity::Common => ItemRarity::Common,
            domain::ItemRarity::Uncommon => ItemRarity::Uncommon,
            domain::ItemRarity::Rare => ItemRarity::Rare,
        }
    }
}

impl From<&domain::Item> for ItemDef {
    /// 정의 한 건을 스냅샷 `catalog.items[]` 항목으로. 장신구 칸은 `accessory_1` 로 적는다.
    fn from(item: &domain::Item) -> ItemDef {
        ItemDef {
            id: item.id.clone(),
            name: item.name.clone(),
            kind: item.kind.into(),
            slot: item.slot.map(|slot| match slot {
                domain::ItemSlot::Weapon => EquipSlot::Weapon,
                domain::ItemSlot::Armor => EquipSlot::Armor,
                domain::ItemSlot::Accessory => EquipSlot::Accessory1,
            }),
            weapon_type: item.weapon_type.map(Into::into),
            rarity: item.rarity.map(Into::into),
            required_level: (item.kind == domain::ItemKind::Equipment)
                .then_some(item.required_level),
            bonus: (item.kind == domain::ItemKind::Equipment).then(|| item.bonus.stats()),
            value: item.value,
            usable: item.usable(),
        }
    }
}

impl From<&Equipment> for EquipmentView {
    fn from(equipment: &Equipment) -> EquipmentView {
        EquipmentView {
            weapon: equipment.weapon.clone(),
            armor: equipment.armor.clone(),
            accessory_1: equipment.accessory_1.clone(),
            accessory_2: equipment.accessory_2.clone(),
        }
    }
}
