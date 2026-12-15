use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed};

use super::fixtures::*;
use crate::army::{Settlement, settle_tamed};
use crate::capture::{TameLedger, TamedMonster};

#[test]
fn solo_player_enlists_first_tamed_monster() {
    let s = settle_tamed(
        &Army::empty(),
        &PendingTamed::empty(),
        &[tamed(5, 12)],
        &[wolf()],
        &[],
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
        &[],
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
        &[],
        &mut ledger,
    );
    let again = settle_tamed(
        &first.army,
        &first.pending,
        &[tamed(5, 9)],
        &[],
        &[],
        &mut ledger,
    );
    assert_eq!(again.army.used_slots(), 1);
    assert!(again.enlisted.is_empty() && again.held.is_empty());
}

fn tamed_at(id: u64, tick: u32) -> TamedMonster {
    TamedMonster {
        tick,
        ..tamed(id, 5)
    }
}

fn pending_ids(s: &Settlement) -> Vec<u64> {
    s.pending.units().iter().map(|u| u.id.0).collect()
}

#[test]
fn fourth_pending_auto_releases_the_oldest() {
    let mut ledger = TameLedger::default();
    let first = settle_tamed(
        &army_of(8),
        &PendingTamed::empty(),
        &[tamed_at(20, 1), tamed_at(21, 2), tamed_at(22, 3)],
        &[wolf()],
        &[],
        &mut ledger,
    );
    assert!(first.auto_released.is_empty());
    let next = settle_tamed(
        &first.army,
        &first.pending,
        &[tamed_at(23, 1)],
        &[wolf()],
        &[],
        &mut ledger,
    );
    assert_eq!(next.auto_released, vec![EntityId(20)]);
    assert_eq!(next.held, vec![EntityId(23)]);
    assert_eq!(pending_ids(&next), vec![21, 22, 23]);
}

#[test]
fn simultaneous_captures_release_by_tick_then_participant_order() {
    let s = settle_tamed(
        &army_of(8),
        &PendingTamed::empty(),
        &[
            tamed_at(30, 9),
            tamed_at(31, 4),
            tamed_at(32, 4),
            tamed_at(33, 6),
            tamed_at(34, 9),
        ],
        &[wolf()],
        &[],
        &mut TameLedger::default(),
    );
    // 틱 순서: 31, 32 (동률은 입력 순서), 33, 30, 34 → 앞의 둘이 방생된다.
    assert_eq!(s.auto_released, vec![EntityId(31), EntityId(32)]);
    assert_eq!(s.held, vec![EntityId(33), EntityId(30), EntityId(34)]);
    assert_eq!(pending_ids(&s), vec![33, 30, 34]);
}

#[test]
fn auto_released_monster_is_not_issued_again() {
    let mut ledger = TameLedger::default();
    let batch = [
        tamed_at(40, 1),
        tamed_at(41, 2),
        tamed_at(42, 3),
        tamed_at(43, 4),
    ];
    let first = settle_tamed(
        &army_of(8),
        &PendingTamed::empty(),
        &batch,
        &[wolf()],
        &[],
        &mut ledger,
    );
    assert_eq!(first.auto_released, vec![EntityId(40)]);
    let again = settle_tamed(
        &first.army,
        &first.pending,
        &batch,
        &[wolf()],
        &[],
        &mut ledger,
    );
    assert!(again.held.is_empty() && again.auto_released.is_empty());
    assert_eq!(pending_ids(&again), vec![41, 42, 43]);
}
