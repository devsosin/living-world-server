//! 착용 중인 장비 4칸.

use std::mem::replace;

use serde::{Deserialize, Serialize};

use super::types::EquipSlot;
use crate::ids::ItemId;

/// 칸마다 아이템 ID 하나 또는 비어 있음. 옛 저장본에는 없어 `serde(default)` 로 읽는다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipment {
    #[serde(default)]
    pub weapon: Option<ItemId>,
    #[serde(default)]
    pub armor: Option<ItemId>,
    #[serde(default)]
    pub accessory_1: Option<ItemId>,
    #[serde(default)]
    pub accessory_2: Option<ItemId>,
}

impl Equipment {
    /// 모든 칸이 비었는가.
    pub fn is_empty(&self) -> bool {
        self.worn().next().is_none()
    }

    /// 그 칸의 아이템.
    pub fn get(&self, slot: EquipSlot) -> Option<&ItemId> {
        match slot {
            EquipSlot::Weapon => self.weapon.as_ref(),
            EquipSlot::Armor => self.armor.as_ref(),
            EquipSlot::Accessory1 => self.accessory_1.as_ref(),
            EquipSlot::Accessory2 => self.accessory_2.as_ref(),
        }
    }

    /// 그 칸을 바꾸고 이전 아이템을 돌려준다.
    pub fn set(&mut self, slot: EquipSlot, item: Option<ItemId>) -> Option<ItemId> {
        let target = match slot {
            EquipSlot::Weapon => &mut self.weapon,
            EquipSlot::Armor => &mut self.armor,
            EquipSlot::Accessory1 => &mut self.accessory_1,
            EquipSlot::Accessory2 => &mut self.accessory_2,
        };
        replace(target, item)
    }

    /// 착용 중인 아이템 (칸 순서).
    pub fn worn(&self) -> impl Iterator<Item = &ItemId> {
        [
            &self.weapon,
            &self.armor,
            &self.accessory_1,
            &self.accessory_2,
        ]
        .into_iter()
        .flatten()
    }
}
