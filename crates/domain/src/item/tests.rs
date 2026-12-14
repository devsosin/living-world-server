use serde_json::json;

use super::*;
use crate::ids::ItemId;
use crate::world::{WorldError, static_world};

fn def(id: &str, kind: ItemKind) -> Item {
    Item {
        id: ItemId::new(id),
        name: id.to_owned(),
        kind,
        slot: None,
        weapon_type: None,
        attack_range: None,
        rarity: None,
        required_level: 1,
        bonus: StatBonus::default(),
        value: 0,
        effect: None,
    }
}

#[test]
fn add_merges_stacks_of_the_same_item() {
    let mut inventory = Inventory::default();
    inventory.add(ItemId::new("herb"), 2);
    inventory.add(ItemId::new("herb"), 3);
    inventory.add(ItemId::new("pelt"), 1);
    assert_eq!(inventory.stacks.len(), 2);
    assert_eq!(inventory.count(&ItemId::new("herb")), 5);
    assert_eq!(inventory.count(&ItemId::new("missing")), 0);
}

#[test]
fn stack_caps_are_20_50_1() {
    assert_eq!(ItemKind::Consumable.stack_cap(), 20);
    assert_eq!(ItemKind::Material.stack_cap(), 50);
    assert_eq!(ItemKind::Equipment.stack_cap(), 1);
}

#[test]
fn try_add_splits_into_capped_stacks_and_fills_existing_ones() {
    let pelt = def("pelt", ItemKind::Material);
    let mut bag = Inventory::default();
    bag.try_add(&pelt, 120).unwrap();
    let counts: Vec<u32> = bag.stacks.iter().map(|s| s.count).collect();
    assert_eq!(counts, [50, 50, 20]);
    bag.try_add(&pelt, 30).unwrap();
    assert_eq!(
        bag.stacks.iter().map(|s| s.count).collect::<Vec<_>>(),
        [50, 50, 50]
    );
    assert_eq!(bag.count(&pelt.id), 150);
}

#[test]
fn full_bag_rejects_atomically() {
    let sword = def("sword", ItemKind::Equipment);
    let mut bag = Inventory {
        capacity: 2,
        ..Inventory::default()
    };
    bag.try_add(&sword, 1).unwrap();
    let before = bag.clone();
    assert_eq!(bag.try_add(&sword, 2), Err(InventoryError::Full));
    assert_eq!(bag, before);
    bag.try_add(&sword, 1).unwrap();
    assert_eq!(bag.try_add(&sword, 1), Err(InventoryError::Full));
}

#[test]
fn room_for_counts_partial_stacks_and_free_slots() {
    let potion = def("potion", ItemKind::Consumable);
    let mut bag = Inventory {
        capacity: 2,
        ..Inventory::default()
    };
    bag.try_add(&potion, 5).unwrap();
    assert_eq!(bag.room_for(&potion), 15 + 20);
}

#[test]
fn remove_is_atomic_and_drops_empty_stacks() {
    let potion = def("potion", ItemKind::Consumable);
    let mut bag = Inventory::default();
    bag.try_add(&potion, 25).unwrap();
    assert_eq!(
        bag.remove(&potion.id, 26),
        Err(InventoryError::NotEnough(potion.id.clone()))
    );
    assert_eq!(bag.count(&potion.id), 25);
    bag.remove(&potion.id, 6).unwrap();
    assert_eq!(bag.stacks.len(), 1);
    assert_eq!(bag.count(&potion.id), 19);
}

#[test]
fn old_inventory_json_loads_with_default_capacity_and_omits_it_again() {
    let bag: Inventory =
        serde_json::from_value(json!({ "stacks": [{ "item": "herb", "count": 3 }] })).unwrap();
    assert_eq!(bag.capacity, DEFAULT_BAG_CAPACITY);
    assert!(
        serde_json::to_value(&bag)
            .unwrap()
            .get("capacity")
            .is_none()
    );
    let big: Inventory = serde_json::from_value(json!({ "stacks": [], "capacity": 30 })).unwrap();
    assert_eq!(big.capacity, 30);
}

#[test]
fn old_item_definition_json_still_loads() {
    let item: Item =
        serde_json::from_value(json!({ "id": "herb", "name": "약초", "kind": "consumable" }))
            .unwrap();
    assert_eq!((item.required_level, item.value), (1, 0));
    assert!(!item.usable());
}

#[test]
fn equipment_defaults_to_empty_and_roundtrips_slots() {
    let mut eq: Equipment = serde_json::from_value(json!({})).unwrap();
    assert!(eq.is_empty());
    assert_eq!(
        eq.set(EquipSlot::Accessory2, Some(ItemId::new("ring"))),
        None
    );
    assert_eq!(eq.get(EquipSlot::Accessory2), Some(&ItemId::new("ring")));
    assert_eq!(
        serde_json::to_value(EquipSlot::Accessory1).unwrap(),
        json!("accessory_1")
    );
}

#[test]
fn validation_flags_inconsistent_definitions() {
    let plain_equipment = def("e", ItemKind::Equipment);
    assert_eq!(
        plain_equipment.validate(),
        Err(ItemDataError::EquipmentWithoutSlot("e".into()))
    );

    let mut weapon = def("w", ItemKind::Equipment);
    weapon.slot = Some(ItemSlot::Weapon);
    assert_eq!(
        weapon.validate(),
        Err(ItemDataError::WeaponWithoutType("w".into()))
    );
    weapon.weapon_type = Some(WeaponType::Bow);
    assert_eq!(weapon.validate(), Ok(()));
    weapon.required_level = 0;
    assert_eq!(
        weapon.validate(),
        Err(ItemDataError::RequiredLevelZero("w".into()))
    );

    let mut armor = def("a", ItemKind::Equipment);
    armor.slot = Some(ItemSlot::Armor);
    armor.weapon_type = Some(WeaponType::Sword);
    assert_eq!(
        armor.validate(),
        Err(ItemDataError::TypeOnNonWeapon("a".into()))
    );

    assert_eq!(
        def("p", ItemKind::Consumable).validate(),
        Err(ItemDataError::ConsumableWithoutEffect("p".into()))
    );
    let mut material = def("m", ItemKind::Material);
    material.rarity = Some(ItemRarity::Rare);
    assert_eq!(
        material.validate(),
        Err(ItemDataError::EquipmentFieldsOnNonEquipment("m".into()))
    );
}

#[test]
fn static_item_list_matches_the_design_counts() {
    let items = static_world().unwrap().items;
    let count = |pred: &dyn Fn(&Item) -> bool| items.iter().filter(|i| pred(i)).count();
    // 소모품: 물약 2 + 식량 꾸러미 + 치유 약초(PHASE 1 이월, design/25 의 소모품 4종).
    assert_eq!(count(&|i| i.kind == ItemKind::Consumable), 4);
    assert_eq!(count(&|i| i.kind == ItemKind::Material), 6);
    assert_eq!(count(&|i| i.slot == Some(ItemSlot::Weapon)), 12);
    assert_eq!(count(&|i| i.slot == Some(ItemSlot::Armor)), 4);
    assert_eq!(count(&|i| i.slot == Some(ItemSlot::Accessory)), 4);
    assert_eq!(count(&|i| i.rarity == Some(ItemRarity::Rare)), 4);
    for kind in [
        WeaponType::Sword,
        WeaponType::Staff,
        WeaponType::Dagger,
        WeaponType::Bow,
    ] {
        assert_eq!(count(&|i| i.weapon_type == Some(kind)), 3, "{kind:?}");
    }
    assert!(
        items
            .iter()
            .filter(|i| i.rarity == Some(ItemRarity::Rare))
            .all(|i| i.value >= 200)
    );
    for start in ["worn_sword", "apprentice_staff", "dagger", "hunting_bow"] {
        let item = items.iter().find(|i| i.id.0 == start).unwrap();
        assert_eq!(item.rarity, Some(ItemRarity::Common));
    }
}

#[test]
fn static_world_rejects_a_bad_item_definition() {
    let mut world = static_world().unwrap();
    world.items.push(def("broken", ItemKind::Equipment));
    assert!(matches!(world.validate(), Err(WorldError::InvalidItem(_))));
}
