//! 정적 아이템 정의 검증 (장비·소모품 필수 항목).

use thiserror::Error;

use super::types::{Item, ItemKind, ItemSlot};

/// 아이템 정의가 올바르지 않다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemDataError {
    #[error("장비 {0} 에 slot 이 없다")]
    EquipmentWithoutSlot(String),
    #[error("장비가 아닌 {0} 에 장비 항목(slot·weapon_type·rarity)이 있다")]
    EquipmentFieldsOnNonEquipment(String),
    #[error("무기 {0} 에 weapon_type 이 없다")]
    WeaponWithoutType(String),
    #[error("무기가 아닌 {0} 에 weapon_type 이 있다")]
    TypeOnNonWeapon(String),
    #[error("{0} 의 required_level 은 1 이상이어야 한다")]
    RequiredLevelZero(String),
    #[error("소모품 {0} 에 effect 가 없다")]
    ConsumableWithoutEffect(String),
}

impl Item {
    /// 정의가 일관된지 검사한다 (보너스는 부호 없는 정수라 0 이상이 타입으로 보장된다).
    ///
    /// # Errors
    /// 처음 발견한 문제를 돌려준다.
    pub fn validate(&self) -> Result<(), ItemDataError> {
        let id = || self.id.0.clone();
        if self.required_level == 0 {
            return Err(ItemDataError::RequiredLevelZero(id()));
        }
        match self.kind {
            ItemKind::Equipment => {
                let slot = self
                    .slot
                    .ok_or_else(|| ItemDataError::EquipmentWithoutSlot(id()))?;
                match (slot, self.weapon_type) {
                    (ItemSlot::Weapon, None) => Err(ItemDataError::WeaponWithoutType(id())),
                    (ItemSlot::Armor | ItemSlot::Accessory, Some(_)) => {
                        Err(ItemDataError::TypeOnNonWeapon(id()))
                    }
                    _ => Ok(()),
                }
            }
            ItemKind::Consumable | ItemKind::Material => {
                if self.slot.is_some() || self.weapon_type.is_some() || self.rarity.is_some() {
                    return Err(ItemDataError::EquipmentFieldsOnNonEquipment(id()));
                }
                if self.kind == ItemKind::Consumable && self.effect.is_none() {
                    return Err(ItemDataError::ConsumableWithoutEffect(id()));
                }
                Ok(())
            }
        }
    }
}
