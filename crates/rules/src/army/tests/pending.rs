use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed};

use super::fixtures::*;
use crate::army::{ArmyCommandError, enlist_pending, release_pending, replace_with_pending};

fn held() -> PendingTamed {
    let mut pending = PendingTamed::empty();
    pending.hold(unit(20)).unwrap();
    pending
}

#[test]
fn enlist_pending_needs_a_free_slot() {
    let (army, rest) = enlist_pending(&army_of(7), &held(), EntityId(20)).unwrap();
    assert!(army.contains(EntityId(20)) && rest.is_empty());
    assert!(matches!(
        enlist_pending(&army_of(8), &held(), EntityId(20)),
        Err(ArmyCommandError::Full { .. })
    ));
}

#[test]
fn release_pending_drops_the_held_unit_only() {
    let (rest, freed) = release_pending(&held(), EntityId(20)).unwrap();
    assert!(rest.is_empty());
    assert_eq!(freed.id, EntityId(20));
    assert_eq!(
        release_pending(&held(), EntityId(21)),
        Err(ArmyCommandError::NotPending(EntityId(21)))
    );
}

#[test]
fn replace_with_pending_swaps_and_clears_the_pending_unit() {
    let (army, rest, released) =
        replace_with_pending(&army_of(8), &held(), EntityId(20), EntityId(4)).unwrap();
    assert!(army.contains(EntityId(20)) && !army.contains(EntityId(4)));
    assert!(rest.is_empty());
    assert_eq!(released.id, EntityId(4));
}

#[test]
fn replace_with_unknown_target_keeps_state() {
    assert_eq!(
        replace_with_pending(&army_of(8), &held(), EntityId(20), EntityId(99)),
        Err(ArmyCommandError::NotInArmy(EntityId(99)))
    );
    assert_eq!(
        replace_with_pending(&Army::empty(), &held(), EntityId(7), EntityId(1)),
        Err(ArmyCommandError::NotPending(EntityId(7)))
    );
}

#[test]
fn pending_refuses_duplicate_ids() {
    let mut pending = held();
    assert!(pending.hold(unit(20)).is_err());
}
