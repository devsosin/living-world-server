use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::stats::Stats;
use living_world_domain::unit::{Army, Unit, UnitGrowth, UnitKind, UnitStatus};
use serde_json::json;

use super::*;

fn unit() -> Unit {
    Unit {
        id: EntityId(7),
        name: "방패병".into(),
        kind: UnitKind::Mercenary,
        stats: Stats {
            max_hp: 80,
            max_mp: 0,
            attack: 6,
            defense: 8,
            accuracy: 4,
            evasion: 2,
        },
        hp: 80,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
    }
}

#[test]
fn army_view_from_phase1_army_keeps_unit_fields_flat_and_adds_the_cap() {
    let mut army = Army::empty();
    army.try_add(unit()).unwrap();
    let value = serde_json::to_value(ArmyView::from(&army)).unwrap();
    assert_eq!(value["units"][0]["name"], json!("방패병"));
    assert!(value["units"][0].get("morale").is_none());
    assert_eq!(value["slots_cap"], json!(army.capacity()));
}

#[test]
fn phase1_army_json_reads_without_phase2_fields() {
    let view: ArmyView = serde_json::from_value(json!({ "units": [] })).unwrap();
    assert!(view.slots_cap.is_none() && view.upkeep_preview.is_none());
    assert_eq!(DEFAULT_MORALE, 70);
}

#[test]
fn tamed_growth_fields_stay_off_the_wire_for_non_monsters() {
    let mut army = Army::empty();
    army.try_add(unit()).unwrap();
    let value = serde_json::to_value(ArmyView::from(&army)).unwrap();
    for key in [
        "species",
        "level",
        "xp",
        "xp_to_next",
        "level_cap",
        "bond",
        "skills",
    ] {
        assert!(value["units"][0].get(key).is_none(), "{key}");
    }
    assert_eq!(DEFAULT_BOND, 20);
}

#[test]
fn tamed_unit_view_carries_growth_flat_with_species_and_xp_to_next() {
    let mut tamed = unit();
    tamed.kind = UnitKind::CapturedMonster {
        species: MonsterSpeciesId::new("wolf"),
    };
    tamed.growth = UnitGrowth::fresh();
    tamed.growth.xp = Some(20);
    let value = serde_json::to_value(UnitView::from(&tamed)).unwrap();
    assert_eq!(value["species"], json!("wolf"));
    assert_eq!(
        (
            value["level"].clone(),
            value["xp"].clone(),
            value["xp_to_next"].clone(),
            value["bond"].clone()
        ),
        (json!(1), json!(20), json!(30), json!(20))
    );
    let back: UnitView = serde_json::from_value(value).unwrap();
    assert_eq!(back.unit.growth.xp, Some(20));
}
