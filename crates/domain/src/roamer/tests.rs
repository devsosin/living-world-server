use super::*;
use crate::ids::LocationId;
use crate::time::GameTime;

fn roamer(respawn_at: Option<GameTime>) -> Roamer {
    Roamer {
        id: RoamerId(1),
        kind: RoamerKind::MonsterGroup,
        anchor: RoamerAnchor::Location {
            location: LocationId::new("north_forest"),
            radius_km: 3.0,
        },
        name: "늑대 무리".to_owned(),
        species: None,
        size: RoamerSize::Few,
        attitude: Attitude::Hostile,
        faction: None,
        respawn_at,
    }
}

#[test]
fn a_defeated_roamer_is_gone_until_its_respawn_time() {
    let defeated = roamer(Some(GameTime(1_000)));
    assert!(!defeated.alive_at(GameTime(999)));
    assert!(defeated.alive_at(GameTime(1_000)));
    assert!(roamer(None).alive_at(GameTime(0)));
}

#[test]
fn only_travellers_and_caravans_follow_routes() {
    assert!(RoamerKind::Traveller.is_route_bound());
    assert!(RoamerKind::Caravan.is_route_bound());
    assert!(!RoamerKind::Patrol.is_route_bound());
    assert!(!RoamerKind::MonsterGroup.is_route_bound());
}
