use living_world_domain::EntityId;

use super::fixtures::*;
use crate::army::{ArmyCommandError, enlist, release, replace};

#[test]
fn release_frees_the_slot_and_allows_reenlist_with_same_id() {
    let full = army_of(8);
    let (army, freed) = release(&full, EntityId(3)).unwrap();
    assert_eq!((army.used_slots(), freed.id), (7, EntityId(3)));
    assert!(!army.contains(EntityId(3)));
    let again = enlist(&army, freed).unwrap();
    assert!(again.contains(EntityId(3)));
}

#[test]
fn release_of_a_unit_not_owned_is_refused() {
    assert_eq!(
        release(&army_of(2), EntityId(99)),
        Err(ArmyCommandError::NotInArmy(EntityId(99)))
    );
}

#[test]
fn replace_swaps_in_a_full_army() {
    let (army, released) = replace(&army_of(8), EntityId(2), unit(9)).unwrap();
    assert_eq!((army.used_slots(), released.id), (8, EntityId(2)));
    assert!(army.contains(EntityId(9)) && !army.contains(EntityId(2)));
}

#[test]
fn failed_replace_changes_nothing() {
    let full = army_of(8);
    assert_eq!(
        replace(&full, EntityId(99), unit(9)),
        Err(ArmyCommandError::NotInArmy(EntityId(99)))
    );
    assert_eq!(
        replace(&full, EntityId(1), unit(2)),
        Err(ArmyCommandError::DuplicateUnit(EntityId(2)))
    );
}
