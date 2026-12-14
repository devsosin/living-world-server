//! 착용·해제 (design/20 "착용 조건").

use living_world_domain::character::{Character, ProficiencyBonus};
use living_world_domain::ids::ItemId;
use living_world_domain::item::{EquipSlot, Inventory, InventoryError, Item, ItemKind, ItemSlot};

use super::errors::{ItemCommandError, Situation};

/// 착용·해제 결과: 새 캐릭터와 바뀐 칸 (`equipment_changed` 이벤트의 값).
#[derive(Debug, Clone, PartialEq)]
pub struct EquipOutcome {
    pub character: Character,
    pub slot: EquipSlot,
    pub from: Option<ItemId>,
    pub to: Option<ItemId>,
}

/// 가방의 장비를 낀다. 칸에 있던 장비는 가방으로 돌아간다. `slot` 은 장신구 칸 지정용이고
/// 생략하면 무기·방어구는 제 칸, 장신구는 빈 칸(없으면 1번)이다. 장비 변경으로 최대 HP·MP 가
/// 줄면 현재 값을 새 최대치로 깎는다.
///
/// 장비는 한 칸을 차지하므로 가방에서 꺼내는 순간 칸이 하나 비어 교체는 가방이 가득 차도 된다.
///
/// # Errors
/// 전투 중, 정의·가방에 없음, 장비 아님, 레벨 미달, 칸 불일치.
pub fn equip(
    character: &Character,
    catalog: &[Item],
    item: &ItemId,
    slot: Option<EquipSlot>,
    situation: Situation,
    proficiency: ProficiencyBonus,
) -> Result<EquipOutcome, ItemCommandError> {
    situation.ensure_free()?;
    let def = find(catalog, item)?;
    let item_slot = match (def.kind, def.slot) {
        (ItemKind::Equipment, Some(item_slot)) => item_slot,
        _ => return Err(ItemCommandError::NotEquipment(item.clone())),
    };
    if character.inventory.count(item) == 0 {
        return Err(ItemCommandError::NotInBag(item.clone()));
    }
    if character.level < def.required_level {
        return Err(ItemCommandError::LevelTooLow {
            required: def.required_level,
            level: character.level,
        });
    }
    let target = target_slot(character, item_slot, slot)?;

    let mut next = character.clone();
    next.inventory
        .remove(item, 1)
        .map_err(|_| ItemCommandError::NotInBag(item.clone()))?;
    let from = next.equipment.set(target, Some(item.clone()));
    if let Some(old) = &from {
        put_back(&mut next.inventory, catalog, old)?;
    }
    settle(&mut next, catalog, proficiency);
    Ok(EquipOutcome {
        character: next,
        slot: target,
        from,
        to: Some(item.clone()),
    })
}

/// 낀 장비를 벗어 가방에 넣는다. 가방이 가득 차면 `BagFull` 로 거절한다.
///
/// # Errors
/// 전투 중, 빈 칸, 가방 가득.
pub fn unequip(
    character: &Character,
    catalog: &[Item],
    slot: EquipSlot,
    situation: Situation,
    proficiency: ProficiencyBonus,
) -> Result<EquipOutcome, ItemCommandError> {
    situation.ensure_free()?;
    let Some(worn) = character.equipment.get(slot).cloned() else {
        return Err(ItemCommandError::NothingEquipped(slot));
    };
    let mut next = character.clone();
    next.equipment.set(slot, None);
    put_back(&mut next.inventory, catalog, &worn)?;
    settle(&mut next, catalog, proficiency);
    Ok(EquipOutcome {
        character: next,
        slot,
        from: Some(worn),
        to: None,
    })
}

fn find<'a>(catalog: &'a [Item], id: &ItemId) -> Result<&'a Item, ItemCommandError> {
    catalog
        .iter()
        .find(|item| &item.id == id)
        .ok_or_else(|| ItemCommandError::UnknownItem(id.clone()))
}

fn put_back(
    inventory: &mut Inventory,
    catalog: &[Item],
    id: &ItemId,
) -> Result<(), ItemCommandError> {
    let def = find(catalog, id)?;
    inventory.try_add(def, 1).map_err(|error| match error {
        InventoryError::Full | InventoryError::NotEnough(_) => ItemCommandError::BagFull,
    })
}

fn target_slot(
    character: &Character,
    item_slot: ItemSlot,
    requested: Option<EquipSlot>,
) -> Result<EquipSlot, ItemCommandError> {
    if let Some(requested) = requested {
        return if requested.item_slot() == item_slot {
            Ok(requested)
        } else {
            Err(ItemCommandError::SlotMismatch {
                item: item_slot,
                requested,
            })
        };
    }
    Ok(match item_slot {
        ItemSlot::Weapon => EquipSlot::Weapon,
        ItemSlot::Armor => EquipSlot::Armor,
        ItemSlot::Accessory => {
            if character.equipment.accessory_1.is_none()
                || character.equipment.accessory_2.is_some()
            {
                EquipSlot::Accessory1
            } else {
                EquipSlot::Accessory2
            }
        }
    })
}

fn settle(character: &mut Character, catalog: &[Item], proficiency: ProficiencyBonus) {
    let effective = character.effective_stats(catalog, proficiency);
    character.clamp_to(effective);
}
