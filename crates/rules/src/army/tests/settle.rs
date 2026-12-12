use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed};

use super::fixtures::*;
use crate::army::settle_tamed;
use crate::capture::TameLedger;

#[test]
fn solo_player_enlists_first_tamed_monster() {
    let s = settle_tamed(
        &Army::empty(),
        &PendingTamed::empty(),
        &[tamed(5, 12)],
        &[wolf()],
        &mut TameLedger::default(),
    );
    assert_eq!((s.army.used_slots(), s.enlisted), (1, vec![EntityId(5)]));
    assert!(s.pending.is_empty() && s.held.is_empty());
    assert_eq!(s.army.units()[0].hp, 12);
}

#[test]
fn overflow_goes_to_pending_in_capture_order() {
    let s = settle_tamed(
        &army_of(7),
        &PendingTamed::empty(),
        &[tamed(20, 5), tamed(21, 6)],
        &[wolf()],
        &mut TameLedger::default(),
    );
    assert_eq!(s.enlisted, vec![EntityId(20)]);
    assert_eq!(s.held, vec![EntityId(21)]);
    assert_eq!(s.army.used_slots(), 8);
    assert!(s.pending.contains(EntityId(21)));
    assert_eq!(s.pending.get(EntityId(21)).unwrap().hp, 6);
}

#[test]
fn already_issued_monster_is_skipped() {
    let mut ledger = TameLedger::default();
    let first = settle_tamed(
        &Army::empty(),
        &PendingTamed::empty(),
        &[tamed(5, 9)],
        &[],
        &mut ledger,
    );
    let again = settle_tamed(
        &first.army,
        &first.pending,
        &[tamed(5, 9)],
        &[],
        &mut ledger,
    );
    assert_eq!(again.army.used_slots(), 1);
    assert!(again.enlisted.is_empty() && again.held.is_empty());
}
