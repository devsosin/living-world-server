use living_world_domain::ids::ItemId;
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
