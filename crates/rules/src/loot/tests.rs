use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_domain::ids::{ItemId, MonsterSpeciesId};
use living_world_domain::item::{
    DropEntry, DropTable, Inventory, Item, PENDING_LOOT_LIMIT, PendingLoot,
};
use living_world_domain::world::static_world;

use super::*;

fn items() -> Vec<Item> {
    static_world().unwrap().items
}

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

fn table() -> DropTable {
    DropTable {
        species: MonsterSpeciesId::new("wolf"),
        rolls: 3,
        nothing: 1,
        entries: vec![
            DropEntry {
                item: id("wolf_pelt"),
                weight: 5,
                min: 1,
                max: 3,
            },
            DropEntry {
                item: id("bone"),
                weight: 2,
                min: 1,
                max: 1,
            },
        ],
    }
}

#[test]
fn the_same_seed_battle_and_unit_roll_the_same_drops() {
    let a = roll_drops(&table(), 7, 12, EntityId(1_000_001));
    let b = roll_drops(&table(), 7, 12, EntityId(1_000_001));
    assert_eq!(a, b);
}

#[test]
fn different_battles_or_units_vary_the_rolls() {
    let mut seen = HashSet::new();
    for battle in 0..40 {
        seen.insert(roll_drops(&table(), 7, battle, EntityId(5)));
    }
    assert!(seen.len() > 5, "{} 가지뿐", seen.len());
    let by_unit: HashSet<_> = (0..40)
        .map(|unit| roll_drops(&table(), 7, 1, EntityId(unit)))
        .collect();
    assert!(by_unit.len() > 5);
}

#[test]
fn drops_stay_inside_the_table_and_amount_range() {
    for battle in 0..200 {
        let drops = roll_drops(&table(), 3, battle, EntityId(9));
        assert!(drops.len() <= 3 * 3);
        assert!(drops.iter().all(|d| d.0 == "wolf_pelt" || d.0 == "bone"));
    }
}

#[test]
fn a_table_without_weight_drops_nothing() {
    let mut empty = table();
    empty.nothing = 0;
    empty.entries.clear();
    assert!(roll_drops(&empty, 1, 1, EntityId(1)).is_empty());
}

#[test]
fn weights_shape_the_frequency() {
    let mut pelt = 0;
    let mut bone = 0;
    for battle in 0..2000 {
        for drop in roll_drops(&table(), 11, battle, EntityId(2)) {
            if drop.0 == "bone" {
                bone += 1;
            } else {
                pelt += 1;
            }
        }
    }
    assert!(pelt > bone * 2, "pelt {pelt} bone {bone}");
}

#[test]
fn deposit_fills_stacks_then_reports_the_overflow() {
    let catalog = items();
    let mut bag = Inventory {
        capacity: 1,
        ..Inventory::default()
    };
    let out = deposit(&mut bag, &catalog, &id("bone"), 70);
    assert_eq!((out.added, out.overflow), (50, 20)); // 재료 한 칸 상한 50
    assert_eq!(bag.count(&id("bone")), 50);
    let none = deposit(&mut bag, &catalog, &id("wolf_pelt"), 1);
    assert_eq!((none.added, none.overflow), (0, 1));
}

#[test]
fn unknown_items_are_ignored() {
    let mut bag = Inventory::default();
    let out = deposit(&mut bag, &items(), &id("nope"), 3);
    assert_eq!((out.added, out.overflow), (0, 0));
}

#[test]
fn hold_merges_the_same_item_and_discards_the_oldest_over_the_limit() {
    let mut pending = Vec::new();
    for (n, raw) in ["a", "b", "c", "d", "e"].iter().enumerate() {
        assert!(hold(&mut pending, &id(raw), 1, n as u64 + 1).is_empty());
    }
    assert_eq!(pending.len(), PENDING_LOOT_LIMIT);
    // 같은 아이템은 합친다 (묶음 수는 그대로).
    assert!(hold(&mut pending, &id("c"), 2, 9).is_empty());
    assert_eq!(pending.len(), PENDING_LOOT_LIMIT);
    assert_eq!(pending[2].count, 3);
    // 6번째 종류가 들어오면 가장 오래된 `a` 가 폐기된다.
    let dropped = hold(&mut pending, &id("f"), 4, 10);
    assert_eq!(dropped.len(), 1);
    assert_eq!((dropped[0].item.clone(), dropped[0].count), (id("a"), 1));
    assert_eq!(pending[0].item, id("b"));
    assert_eq!(pending.last().unwrap().gained_seq, 10);
}

#[test]
fn claim_moves_what_fits_and_keeps_the_rest_pending() {
    let catalog = items();
    let mut bag = Inventory {
        capacity: 1,
        ..Inventory::default()
    };
    let mut pending = vec![PendingLoot {
        item: id("bone"),
        count: 70,
        gained_seq: 3,
    }];
    let out = claim(&mut bag, &mut pending, &catalog, &id("bone")).unwrap();
    assert_eq!((out.claimed, out.remaining), (50, 20));
    assert_eq!(pending[0].count, 20);
    // 가방이 차 있으면 거절하고 아무것도 바뀌지 않는다.
    let before = pending.clone();
    assert_eq!(
        claim(&mut bag, &mut pending, &catalog, &id("bone")),
        Err(ClaimError::BagFull)
    );
    assert_eq!(pending, before);
    assert_eq!(
        claim(&mut bag, &mut pending, &catalog, &id("iron_ore")),
        Err(ClaimError::NotPending(id("iron_ore")))
    );
    bag.capacity = 2;
    let last = claim(&mut bag, &mut pending, &catalog, &id("bone")).unwrap();
    assert_eq!(last.remaining, 0);
    assert!(pending.is_empty());
}
