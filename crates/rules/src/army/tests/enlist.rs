use living_world_domain::EntityId;
use living_world_domain::unit::{Army, UnitStatus};

use super::fixtures::*;
use crate::army::{ArmyCommandError, enlist, unit_from_tamed};

#[test]
fn first_enlist_into_empty_army_takes_one_slot() {
    let army = enlist(&Army::empty(), unit(1)).unwrap();
    assert_eq!((army.used_slots(), army.capacity()), (1, 8));
    assert!(army.contains(EntityId(1)));
}

#[test]
fn eighth_fits_and_ninth_is_refused_with_candidates() {
    let full = army_of(8);
    assert_eq!(full.used_slots(), 8);
    let Err(ArmyCommandError::Full { unit, candidates }) = enlist(&full, unit(9)) else {
        panic!("가득 찬 부대는 거절해야 한다")
    };
    assert_eq!(unit.id, EntityId(9));
    let ids: Vec<u64> = candidates.iter().map(|c| c.id.0).collect();
    assert_eq!(ids, (1..=8).collect::<Vec<_>>());
    assert_eq!((candidates[0].hp, candidates[0].max_hp), (30, 30));
    assert_eq!(full, army_of(8), "거절해도 부대는 그대로");
}

#[test]
fn duplicate_id_is_refused() {
    let army = army_of(2);
    assert_eq!(
        enlist(&army, unit(2)),
        Err(ArmyCommandError::DuplicateUnit(EntityId(2)))
    );
}

#[test]
fn tamed_monster_becomes_unit_with_species_stats_and_capture_hp() {
    let built = unit_from_tamed(&tamed(5, 12), Some(&wolf()), &[]);
    assert_eq!(
        (built.id, built.hp, built.status),
        (EntityId(5), 12, UnitStatus::Ready)
    );
    assert_eq!((built.name.as_str(), built.stats), ("늑대", stats(30)));
}

#[test]
fn hp_is_capped_and_zero_hp_is_injured_and_unknown_species_falls_back() {
    let over = unit_from_tamed(&tamed(5, 99), Some(&wolf()), &[]);
    assert_eq!(over.hp, 30);
    let down = unit_from_tamed(&tamed(6, 0), None, &[]);
    assert_eq!(down.status, UnitStatus::Injured);
    assert_eq!(down.stats, stats(30), "종 정의가 없으면 포획 때 능력치");
}
