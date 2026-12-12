use super::*;
use crate::EntityId;
use crate::ids::MonsterSpeciesId;
use crate::stats::Stats;

fn unit(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("unit-{id}"),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: Stats {
            max_hp: 10,
            max_mp: 0,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
        },
        hp: 10,
        status: UnitStatus::Ready,
    }
}

#[test]
fn empty_army_is_zero_of_eight() {
    let army = Army::empty();
    assert_eq!((army.used_slots(), army.capacity()), (0, 8));
}

#[test]
fn ninth_unit_is_rejected_and_returned_with_its_id() {
    let mut army = Army::empty();
    for id in 1..=8 {
        army.try_add(unit(id)).unwrap();
    }
    let error = army.try_add(unit(9)).unwrap_err();
    assert_eq!(error, ArmyError::Full(Box::new(unit(9))));
    assert_eq!(army.used_slots(), 8);
}

#[test]
fn duplicate_unit_id_is_rejected() {
    let mut army = Army::empty();
    army.try_add(unit(1)).unwrap();
    assert_eq!(
        army.try_add(unit(1)),
        Err(ArmyError::DuplicateUnit(EntityId(1)))
    );
}

#[test]
fn deserializing_an_overfull_army_fails() {
    let units: Vec<Unit> = (1..=9).map(unit).collect();
    let json = serde_json::json!({ "units": units }).to_string();
    assert!(serde_json::from_str::<Army>(&json).is_err());
}

#[test]
fn army_roundtrips_through_json() {
    let mut army = Army::empty();
    army.try_add(unit(1)).unwrap();
    let json = serde_json::to_string(&army).unwrap();
    assert_eq!(serde_json::from_str::<Army>(&json).unwrap(), army);
}

#[test]
fn pending_holds_three_and_releases_the_oldest_on_the_fourth() {
    let mut pending = PendingTamed::empty();
    for id in 1..=3 {
        assert_eq!(pending.hold(unit(id)), Ok(None));
    }
    let evicted = pending.hold(unit(4)).unwrap().unwrap();
    assert_eq!(evicted.id, EntityId(1));
    let ids: Vec<_> = pending.units().iter().map(|u| u.id.0).collect();
    assert_eq!(ids, vec![2, 3, 4]);
    assert!(pending.hold(unit(4)).is_err());
}
