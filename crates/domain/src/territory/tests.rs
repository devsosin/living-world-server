use super::*;
use crate::ids::{FactionId, RegionId};

fn territory() -> Territory {
    Territory {
        region: RegionId::new("gray_borderlands"),
        controller: FactionId::new("redfang_orcs"),
        stability: 40,
        contested: true,
        garrison: 30,
    }
}

#[test]
fn transfer_ends_the_dispute_and_empties_the_garrison() {
    let mut t = territory();
    t.transfer(FactionId::new("arden_kingdom"));
    assert_eq!(t.controller, FactionId::new("arden_kingdom"));
    assert!(!t.contested);
    assert!(!t.has_guards());
}

#[test]
fn stability_is_clamped_to_0_100() {
    let mut t = territory();
    t.shift_stability(500);
    assert_eq!(t.stability, 100);
    t.shift_stability(-500);
    assert_eq!(t.stability, 0);
}

#[test]
fn losing_more_garrison_than_held_fails_and_changes_nothing() {
    let mut t = territory();
    assert_eq!(
        t.lose_garrison(31),
        Err(TerritoryError::NotEnoughGarrison { need: 31, have: 30 })
    );
    assert_eq!(t.garrison, 30);
    t.lose_garrison(30).unwrap();
    assert!(!t.has_guards());
}

#[test]
fn stability_above_100_fails_the_check() {
    let mut t = territory();
    t.stability = 101;
    assert_eq!(t.check(), Err(TerritoryError::StabilityOutOfRange(101)));
    assert!(territory().check().is_ok());
}

#[test]
fn serde_roundtrip() {
    let json = serde_json::to_string(&territory()).unwrap();
    assert_eq!(
        serde_json::from_str::<Territory>(&json).unwrap(),
        territory()
    );
}
