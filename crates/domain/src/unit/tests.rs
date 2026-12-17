use super::*;
use crate::EntityId;
use crate::attributes::Attributes;
use crate::ids::MonsterSpeciesId;

fn unit(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("unit-{id}"),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: Attributes {
            max_hp: 10,
            max_mp: 0,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
        },
        hp: 10,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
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
    let units: Vec<Unit> = (1..=13).map(unit).collect();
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

#[test]
fn old_saves_without_growth_fields_open_as_level_one() {
    let json = serde_json::to_value(unit(3)).unwrap();
    for key in ["level", "xp", "bond", "skills"] {
        assert!(json.get(key).is_none(), "{key}");
    }
    let parsed: Unit = serde_json::from_value(json).unwrap();
    assert_eq!(parsed.growth, UnitGrowth::default());
    assert_eq!(
        (
            parsed.growth.level_or_default(),
            parsed.growth.xp_or_default(),
            parsed.growth.bond_or_default()
        ),
        (1, 0, 20)
    );
}

#[test]
fn fresh_growth_is_level_one_xp_zero_bond_twenty_and_roundtrips_flat() {
    let mut tamed = unit(4);
    tamed.growth = UnitGrowth::fresh();
    let json = serde_json::to_value(&tamed).unwrap();
    assert_eq!(
        (
            json["level"].as_u64(),
            json["xp"].as_u64(),
            json["bond"].as_u64()
        ),
        (Some(1), Some(0), Some(20))
    );
    assert_eq!(serde_json::from_value::<Unit>(json).unwrap(), tamed);
}

#[test]
fn command_cap_follows_the_level_up_to_twelve() {
    let caps = [0, 1, 2, 3, 6, 10, 12, 30].map(slot_cap);
    assert_eq!(caps, [8, 8, 8, 9, 10, 11, 12, 12]);
}

#[test]
fn set_level_grows_the_cap_and_keeps_existing_units() {
    let mut army = Army::empty();
    for id in 1..=8 {
        army.try_add(unit(id)).unwrap();
    }
    assert!(army.try_add(unit(9)).is_err());
    army.set_level(3);
    assert_eq!(army.capacity(), 9);
    army.try_add(unit(9)).unwrap();
    assert_eq!(army.used_slots(), 9);
}

#[test]
fn an_army_saved_beyond_eight_loads_and_old_units_default_to_morale_seventy() {
    let units: Vec<Unit> = (1..=11).map(unit).collect();
    let json = serde_json::json!({ "units": units }).to_string();
    let army: Army = serde_json::from_str(&json).unwrap();
    assert_eq!(army.used_slots(), 11);
    assert_eq!(
        army.get(EntityId(1)).unwrap().upkeep.morale_or_default(),
        70
    );
    // 옛 저장본(사기 필드 없음)은 다시 써도 필드가 늘지 않는다.
    assert!(!json.contains("morale"));
}
