use super::*;
use crate::ids::{LocationId, RouteId};
use crate::roamer::{RoamerAnchor, RoamerKind};

fn world() -> StaticWorld {
    static_world().unwrap()
}

#[test]
fn anchors_follow_the_design_counts() {
    let world = world();
    let of_kind = |kind| world.roamers.iter().filter(|r| r.kind == kind).count();
    assert_eq!(of_kind(RoamerKind::MonsterGroup), 19);
    assert_eq!(of_kind(RoamerKind::Patrol), 4);
    assert_eq!(
        of_kind(RoamerKind::Traveller) + of_kind(RoamerKind::Caravan),
        world.map.routes.len()
    );
    // 위험도만큼의 무리가 그 장소에 묶여 있다.
    let at = |id: &str| {
        world
            .roamers
            .iter()
            .filter(|r| r.kind == RoamerKind::MonsterGroup)
            .filter(|r| matches!(&r.anchor, RoamerAnchor::Location { location, .. } if location.0 == id))
            .count()
    };
    assert_eq!(at("north_forest"), 2);
    assert_eq!(at("gray_gorge"), 4);
}

#[test]
fn an_unknown_anchor_location_is_rejected() {
    let mut world = world();
    world.roamers[0].anchor = RoamerAnchor::Location {
        location: LocationId::new("nowhere"),
        radius_km: 3.0,
    };
    assert!(matches!(
        world.validate(),
        Err(WorldError::UnknownReference { kind: "장소", .. })
    ));
}

#[test]
fn an_unknown_route_is_rejected() {
    let mut world = world();
    let traveller = world
        .roamers
        .iter_mut()
        .find(|r| r.kind == RoamerKind::Traveller)
        .unwrap();
    traveller.anchor = RoamerAnchor::Route {
        route: RouteId::new("nowhere"),
    };
    assert!(matches!(
        world.validate(),
        Err(WorldError::UnknownReference { kind: "경로", .. })
    ));
}

#[test]
fn a_route_bound_kind_cannot_sit_on_a_location() {
    let mut world = world();
    let traveller = world
        .roamers
        .iter_mut()
        .find(|r| r.kind == RoamerKind::Traveller)
        .unwrap();
    traveller.anchor = RoamerAnchor::Location {
        location: LocationId::new("gate"),
        radius_km: 3.0,
    };
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidRoamer(_))
    ));
}

#[test]
fn duplicate_roamer_ids_are_rejected() {
    let mut world = world();
    world.roamers[1].id = world.roamers[0].id;
    assert!(matches!(
        world.validate(),
        Err(WorldError::Duplicate {
            kind: "배회 개체",
            ..
        })
    ));
}
