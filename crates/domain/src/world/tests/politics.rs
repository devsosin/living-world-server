use super::*;
use crate::faction::{Diplomacy, FactionError};
use crate::ids::{FactionId, RegionId};
use crate::territory::TerritoryError;

fn world() -> StaticWorld {
    static_world().unwrap()
}

fn id(value: &str) -> FactionId {
    FactionId::new(value)
}

#[test]
fn three_factions_and_five_territories_load() {
    let world = world();
    assert_eq!(world.factions.len(), 3);
    assert_eq!(world.territories.len(), 5);
    assert_eq!(world.territories.len(), world.map.regions.len());
}

#[test]
fn initial_control_follows_the_design() {
    let world = world();
    let controller = |region: &str| {
        world
            .territories
            .iter()
            .find(|t| t.region == RegionId::new(region))
            .map(|t| t.controller.clone())
    };
    assert_eq!(controller("arden_kingdom"), Some(id("arden_kingdom")));
    assert_eq!(controller("gray_borderlands"), Some(id("redfang_orcs")));
    assert_eq!(controller("east_trade_region"), Some(id("merchant_league")));
}

#[test]
fn orcs_start_short_of_food_and_in_tension_with_the_kingdom() {
    let world = world();
    let orcs = world
        .factions
        .iter()
        .find(|f| f.id == id("redfang_orcs"))
        .unwrap();
    let kingdom = world
        .factions
        .iter()
        .find(|f| f.id == id("arden_kingdom"))
        .unwrap();
    assert!(orcs.resources.food < kingdom.resources.food);
    assert!(orcs.resources.troops > 0);
    assert_eq!(
        orcs.diplomacy_with(&id("arden_kingdom")),
        Some(Diplomacy::Tension)
    );
}

#[test]
fn json_roundtrip_keeps_factions_and_territories() {
    let world = world();
    let again = StaticWorld::from_json(&world.to_json().unwrap()).unwrap();
    assert_eq!(again.factions, world.factions);
    assert_eq!(again.territories, world.territories);
}

#[test]
fn troops_over_the_cap_are_rejected() {
    let mut world = world();
    world.factions[0].resources.troops = world.factions[0].troops_cap + 1;
    assert!(matches!(
        world.validate(),
        Err(WorldError::Faction {
            source: FactionError::TroopsOverCap { .. },
            ..
        })
    ));
}

#[test]
fn stability_over_100_is_rejected() {
    let mut world = world();
    world.territories[0].stability = 101;
    assert!(matches!(
        world.validate(),
        Err(WorldError::Territory {
            source: TerritoryError::StabilityOutOfRange(101),
            ..
        })
    ));
}

#[test]
fn a_region_without_territory_is_rejected() {
    let mut world = world();
    world.territories.pop();
    assert!(matches!(
        world.validate(),
        Err(WorldError::MissingTerritory(_))
    ));
}

#[test]
fn duplicate_or_dangling_references_are_rejected() {
    let mut world = world();
    world.territories[1].controller = id("ghosts");
    assert!(matches!(
        world.validate(),
        Err(WorldError::UnknownReference { .. })
    ));
    let mut world = self::world();
    world.factions[1].id = world.factions[0].id.clone();
    assert!(matches!(
        world.validate(),
        Err(WorldError::Duplicate { .. })
    ));
}

#[test]
fn asymmetric_diplomacy_is_rejected() {
    let mut world = world();
    world.factions[0].diplomacy[0].state = Diplomacy::War;
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidDiplomacy(_))
    ));
}
