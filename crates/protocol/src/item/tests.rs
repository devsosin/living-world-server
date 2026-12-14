use living_world_domain::ids::ItemId;
use living_world_domain::world::static_world;
use serde_json::json;

use super::*;

#[test]
fn item_def_omits_equipment_fields_for_materials_and_defaults_usable() {
    let def: ItemDef = serde_json::from_value(json!({
        "id": "wolf_pelt", "name": "늑대 가죽", "kind": "material", "value": 8
    }))
    .unwrap();
    assert_eq!(def.slot, None);
    assert!(!def.usable);
    assert_eq!(
        serde_json::to_value(&def).unwrap(),
        json!({ "id": "wolf_pelt", "name": "늑대 가죽", "kind": "material", "value": 8 })
    );
}

#[test]
fn inventory_without_capacity_reads_as_old_phase0_json() {
    let inventory: InventoryView =
        serde_json::from_value(json!({ "stacks": [{ "item": "herb", "count": 3 }] })).unwrap();
    assert_eq!(inventory.capacity, None);
    assert_eq!(inventory.stacks.len(), 1);
}

#[test]
fn equipment_serializes_empty_slots_as_null() {
    let equipment = EquipmentView {
        weapon: Some(ItemId::new("worn_sword")),
        ..EquipmentView::default()
    };
    assert_eq!(
        serde_json::to_value(equipment).unwrap(),
        json!({ "weapon": "worn_sword", "armor": null, "accessory_1": null, "accessory_2": null })
    );
}

#[test]
fn enum_names_are_snake_case() {
    assert_eq!(
        serde_json::to_value(EquipSlot::Accessory2).unwrap(),
        json!("accessory_2")
    );
    assert_eq!(
        serde_json::to_value(ItemSource::DungeonRoom).unwrap(),
        json!("dungeon_room")
    );
    assert_eq!(
        serde_json::to_value(WeaponType::Dagger).unwrap(),
        json!("dagger")
    );
}

#[test]
fn a_domain_item_converts_to_a_catalog_def() {
    let world = static_world().unwrap();
    let sword = world.items.iter().find(|i| i.id.0 == "iron_sword").unwrap();
    let def = ItemDef::from(sword);
    assert_eq!(def.slot, Some(EquipSlot::Weapon));
    assert_eq!(def.weapon_type, Some(WeaponType::Sword));
    assert_eq!(
        (def.required_level, def.bonus.unwrap().attack),
        (Some(3), 5)
    );
    let potion = world
        .items
        .iter()
        .find(|i| i.id.0 == "health_potion")
        .unwrap();
    let def = ItemDef::from(potion);
    assert!(def.usable && def.bonus.is_none() && def.slot.is_none());
    let ring = world.items.iter().find(|i| i.id.0 == "focus_ring").unwrap();
    assert_eq!(ItemDef::from(ring).slot, Some(EquipSlot::Accessory1));
}
