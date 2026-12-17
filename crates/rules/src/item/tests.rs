use living_world_domain::character::{Character, ProficiencyBonus};
use living_world_domain::ids::ItemId;
use living_world_domain::item::{EquipSlot, Item};
use living_world_domain::world::static_world;

use super::*;
use crate::tests::character_at;

fn catalog() -> Vec<Item> {
    static_world().unwrap().items
}

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

fn hero(level: u32, bag: &[&str]) -> Character {
    let items = catalog();
    let mut hero = character_at("a");
    hero.level = level;
    hero.stats = hero.job.stats_at(level);
    hero.hp = 10;
    for raw in bag {
        let def = items.iter().find(|i| i.id.0 == *raw).unwrap();
        hero.inventory.try_add(def, 1).unwrap();
    }
    hero
}

fn put_on(
    hero: &Character,
    raw: &str,
    slot: Option<EquipSlot>,
) -> Result<EquipOutcome, ItemCommandError> {
    equip(
        hero,
        &catalog(),
        &id(raw),
        slot,
        Situation::Free,
        ProficiencyBonus::default(),
    )
}

#[test]
fn equipping_moves_the_item_from_bag_to_slot_and_raises_effective_stats() {
    let hero = hero(1, &["worn_sword"]);
    let out = put_on(&hero, "worn_sword", None).unwrap();
    assert_eq!(out.slot, EquipSlot::Weapon);
    assert_eq!(
        (out.from.clone(), out.to.clone()),
        (None, Some(id("worn_sword")))
    );
    assert_eq!(out.character.inventory.count(&id("worn_sword")), 0);
    let stats = out
        .character
        .effective_stats(&catalog(), ProficiencyBonus::default());
    assert_eq!(stats.attack, hero.job.stats_at(1).attack + 2);
}

#[test]
fn replaced_gear_returns_to_the_bag_even_when_the_bag_is_full() {
    let mut hero = hero(3, &["worn_sword", "iron_sword"]);
    hero = put_on(&hero, "worn_sword", None).unwrap().character;
    let items = catalog();
    hero.inventory.capacity = 1; // iron_sword 한 칸만 찬 상태
    assert_eq!(hero.inventory.used_slots(), 1);
    let _ = &items;
    let out = put_on(&hero, "iron_sword", None).unwrap();
    assert_eq!(out.from, Some(id("worn_sword")));
    assert_eq!(out.character.inventory.count(&id("worn_sword")), 1);
    assert_eq!(out.character.equipment.weapon, Some(id("iron_sword")));
}

#[test]
fn level_too_low_is_rejected_without_changes() {
    let hero = hero(1, &["iron_sword"]);
    assert_eq!(
        put_on(&hero, "iron_sword", None),
        Err(ItemCommandError::LevelTooLow {
            required: 3,
            level: 1
        })
    );
}

#[test]
fn wrong_slot_is_a_slot_mismatch() {
    let hero = hero(2, &["leather_armor"]);
    let err = put_on(&hero, "leather_armor", Some(EquipSlot::Weapon)).unwrap_err();
    assert!(matches!(
        err,
        ItemCommandError::SlotMismatch {
            requested: EquipSlot::Weapon,
            ..
        }
    ));
}

#[test]
fn accessories_fill_two_slots_then_replace_the_first() {
    let hero = hero(3, &["bone_charm", "focus_ring", "power_band"]);
    let a = put_on(&hero, "bone_charm", None).unwrap();
    assert_eq!(a.slot, EquipSlot::Accessory1);
    let b = put_on(&a.character, "focus_ring", None).unwrap();
    assert_eq!(b.slot, EquipSlot::Accessory2);
    let c = put_on(&b.character, "power_band", None).unwrap();
    assert_eq!(
        (c.slot, c.from),
        (EquipSlot::Accessory1, Some(id("bone_charm")))
    );
    let pinned = put_on(&b.character, "power_band", Some(EquipSlot::Accessory2)).unwrap();
    assert_eq!(pinned.from, Some(id("focus_ring")));
}

#[test]
fn unknown_missing_and_non_equipment_items_are_rejected() {
    let hero = hero(1, &["health_potion"]);
    assert_eq!(
        put_on(&hero, "nope", None),
        Err(ItemCommandError::UnknownItem(id("nope")))
    );
    assert_eq!(
        put_on(&hero, "worn_sword", None),
        Err(ItemCommandError::NotInBag(id("worn_sword")))
    );
    assert_eq!(
        put_on(&hero, "health_potion", None),
        Err(ItemCommandError::NotEquipment(id("health_potion")))
    );
}

#[test]
fn battle_blocks_equip_unequip_and_use() {
    let hero = hero(1, &["worn_sword", "health_potion"]);
    let items = catalog();
    let p = ProficiencyBonus::default();
    assert_eq!(
        equip(
            &hero,
            &items,
            &id("worn_sword"),
            None,
            Situation::InBattle,
            p
        ),
        Err(ItemCommandError::InBattle)
    );
    assert_eq!(
        unequip(&hero, &items, EquipSlot::Weapon, Situation::InBattle, p),
        Err(ItemCommandError::InBattle)
    );
    let eff = hero.effective_stats(&items, p);
    assert_eq!(
        use_item(
            &hero,
            &items,
            &id("health_potion"),
            Situation::InBattle,
            eff
        ),
        Err(ItemCommandError::InBattle)
    );
}

#[test]
fn unequip_returns_to_bag_and_rejects_when_full_or_empty() {
    let items = catalog();
    let p = ProficiencyBonus::default();
    let worn = put_on(&hero(1, &["worn_sword"]), "worn_sword", None)
        .unwrap()
        .character;
    assert_eq!(
        unequip(&worn, &items, EquipSlot::Armor, Situation::Free, p),
        Err(ItemCommandError::NothingEquipped(EquipSlot::Armor))
    );
    let off = unequip(&worn, &items, EquipSlot::Weapon, Situation::Free, p).unwrap();
    assert_eq!(off.character.inventory.count(&id("worn_sword")), 1);
    assert!(off.character.equipment.is_empty());

    let mut full = worn.clone();
    full.inventory.capacity = 0;
    assert_eq!(
        unequip(&full, &items, EquipSlot::Weapon, Situation::Free, p),
        Err(ItemCommandError::BagFull)
    );
    assert_eq!(
        full.equipment.weapon,
        Some(id("worn_sword")),
        "입력은 그대로"
    );
}

#[test]
fn removing_max_hp_gear_clamps_current_hp() {
    let items = catalog();
    let p = ProficiencyBonus::default();
    let mut hero = hero(2, &["leather_armor"]);
    hero = put_on(&hero, "leather_armor", None).unwrap().character;
    let max = hero.effective_stats(&items, p).max_hp;
    hero.hp = max;
    let off = unequip(&hero, &items, EquipSlot::Armor, Situation::Free, p).unwrap();
    assert_eq!(off.character.hp, max - 10);
    assert_eq!(
        off.character.hp,
        off.character.effective_stats(&items, p).max_hp
    );
}

#[test]
fn effective_stats_is_deterministic_and_applies_the_proficiency_hook() {
    let items = catalog();
    let hero = put_on(&hero(1, &["worn_sword"]), "worn_sword", None)
        .unwrap()
        .character;
    let none = ProficiencyBonus::default();
    assert_eq!(
        hero.effective_stats(&items, none),
        hero.effective_stats(&items, none)
    );
    let boosted = hero.effective_stats(
        &items,
        ProficiencyBonus {
            attack_percent: 30,
            accuracy_percent: 6,
            ..Default::default()
        },
    );
    let base = hero.effective_stats(&items, none);
    assert_eq!(boosted.attack, base.attack + base.attack * 30 / 100);
    assert_eq!(boosted.accuracy, base.accuracy + base.accuracy * 6 / 100);
    assert_eq!(boosted.max_hp, base.max_hp);
}

#[test]
fn potions_heal_up_to_the_effective_max_and_are_consumed() {
    let items = catalog();
    let mut hero = hero(1, &["health_potion", "mana_potion", "food_pack"]);
    let eff = hero.effective_stats(&items, ProficiencyBonus::default());
    hero.hp = eff.max_hp - 15;
    let used = use_item(&hero, &items, &id("health_potion"), Situation::Free, eff).unwrap();
    assert_eq!((used.hp, used.character.hp), (15, eff.max_hp));
    assert_eq!(used.character.inventory.count(&id("health_potion")), 0);
    let food = use_item(&hero, &items, &id("food_pack"), Situation::Free, eff).unwrap();
    assert_eq!((food.food, food.character.food), (10, hero.food + 10));
    // MP 가득 → 마나 물약은 아낀다
    let mut full_mp = hero.clone();
    full_mp.mp = eff.max_mp;
    assert_eq!(
        use_item(&full_mp, &items, &id("mana_potion"), Situation::Free, eff),
        Err(ItemCommandError::NoEffect(id("mana_potion")))
    );
}

#[test]
fn equipment_and_missing_items_cannot_be_used() {
    let items = catalog();
    let hero = hero(1, &["worn_sword"]);
    let eff = hero.effective_stats(&items, ProficiencyBonus::default());
    assert_eq!(
        use_item(&hero, &items, &id("worn_sword"), Situation::Free, eff),
        Err(ItemCommandError::NotUsable(id("worn_sword")))
    );
    assert_eq!(
        use_item(&hero, &items, &id("health_potion"), Situation::Free, eff),
        Err(ItemCommandError::NotInBag(id("health_potion")))
    );
}

#[test]
fn discard_removes_the_count_and_rejects_shortfalls_and_battle() {
    let hero = hero(1, &["health_potion", "health_potion", "health_potion"]);
    let next = discard(&hero, &id("health_potion"), 2, Situation::Free).unwrap();
    assert_eq!(next.inventory.count(&id("health_potion")), 1);
    assert_eq!(
        discard(&hero, &id("health_potion"), 4, Situation::Free),
        Err(ItemCommandError::NotInBag(id("health_potion")))
    );
    assert_eq!(
        discard(&hero, &id("health_potion"), 0, Situation::Free),
        Err(ItemCommandError::NotInBag(id("health_potion")))
    );
    assert_eq!(
        discard(&hero, &id("health_potion"), 1, Situation::InBattle),
        Err(ItemCommandError::InBattle)
    );
}
