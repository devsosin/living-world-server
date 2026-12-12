use living_world_domain::map::{GameMap, Terrain};

use super::super::{ModeProfile, MovementMode, find_path_with};
use super::fixture::{MapBuilder, point};

fn road_map() -> GameMap {
    MapBuilder::new()
        .road(point(10.0, 50.0), point(14.0, 50.0), false)
        .build()
}

fn walk_with(speed_multiplier: f64) -> ModeProfile {
    ModeProfile {
        speed_multiplier,
        ..MovementMode::Walk.profile()
    }
}

#[test]
fn walk_profile_is_neutral() {
    let profile = MovementMode::Walk.profile();
    assert_eq!(profile.speed_multiplier, 1.0);
    assert!(profile.uses_roads);
    assert_eq!((profile.terrain_multiplier)(Terrain::Water), None);
    assert_eq!((profile.terrain_multiplier)(Terrain::Plain), Some(0.7));
}

#[test]
fn speed_multiplier_changes_travel_time() {
    let map = road_map();
    let time = |multiplier| {
        find_path_with(
            &map,
            MovementMode::Walk,
            walk_with(multiplier),
            point(10.0, 50.0),
            point(14.0, 50.0),
        )
        .expect("path")
        .total_seconds()
    };
    assert_eq!(time(1.0), 3600);
    assert_eq!(time(2.0), 1800);
    assert_eq!(time(0.5), 7200);
}

fn fly(_terrain: Terrain) -> Option<f64> {
    Some(1.0)
}

#[test]
fn terrain_rule_is_pluggable() {
    // 물 띠가 길을 막아도 지형 규칙이 물을 허용하면 일직선으로 간다.
    let map = MapBuilder::new()
        .paint(Terrain::Water, [20, 21], [0, 99])
        .build();
    let profile = ModeProfile {
        terrain_multiplier: fly,
        ..MovementMode::Walk.profile()
    };
    let path = find_path_with(
        &map,
        MovementMode::Walk,
        profile,
        point(10.5, 40.5),
        point(30.5, 40.5),
    )
    .expect("path");
    assert_eq!(path.total_seconds(), 5 * 3600); // 20 km ÷ 4 km/h
}

#[test]
fn road_is_ignored_when_mode_does_not_use_roads() {
    let map = road_map();
    let profile = ModeProfile {
        uses_roads: false,
        ..MovementMode::Walk.profile()
    };
    let path = find_path_with(
        &map,
        MovementMode::Walk,
        profile,
        point(10.0, 50.0),
        point(14.0, 50.0),
    )
    .expect("path");
    assert_eq!(path.total_seconds(), 5143);
}
