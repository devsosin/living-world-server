//! 내장 정적 월드 위에서의 길찾기.

use living_world_domain::ids::LocationId;
use living_world_domain::map::{GameMap, MapPoint};
use living_world_domain::world::static_world;

use super::super::{MovementMode, PathError, find_path};

fn map() -> GameMap {
    static_world().expect("world").map
}

fn at(map: &GameMap, id: &str) -> MapPoint {
    map.location(&LocationId::new(id)).expect("node").point
}

#[test]
fn every_location_pair_is_reachable_on_foot() {
    let map = map();
    let gate = at(&map, "gate");
    for location in &map.locations {
        let path = find_path(&map, MovementMode::Walk, gate, location.point);
        assert!(path.is_ok(), "{:?}: {path:?}", location.id);
    }
}

#[test]
fn road_between_nodes_is_cheaper_than_the_same_trip_without_roads() {
    let mut map = map();
    let (gate, east) = (at(&map, "gate"), at(&map, "east_trade_road"));
    let with_roads = find_path(&map, MovementMode::Walk, gate, east)
        .expect("path")
        .total_seconds();
    map.routes.clear();
    let without = find_path(&map, MovementMode::Walk, gate, east)
        .expect("path")
        .total_seconds();
    assert!(with_roads < without, "{with_roads} < {without}");
}

#[test]
fn lake_cell_is_not_a_valid_destination() {
    let map = map();
    let lake = MapPoint { x: 60.5, y: 47.5 };
    let result = find_path(&map, MovementMode::Walk, at(&map, "gate"), lake);
    assert_eq!(result, Err(PathError::Impassable(lake)));
}

#[test]
fn off_road_trip_avoids_the_river_and_lake() {
    let mut map = map();
    map.routes.clear();
    let from = MapPoint { x: 40.5, y: 45.5 };
    let to = MapPoint { x: 70.5, y: 45.5 };
    let path = find_path(&map, MovementMode::Walk, from, to).expect("path");
    // 강(x 48~49)은 y 52~56 틈으로만 건넌다.
    assert!(
        path.points.iter().any(|p| (52.0..57.0).contains(&p.y)),
        "{:?}",
        path.points
    );
}

#[test]
fn real_world_path_is_deterministic() {
    let map = map();
    let (from, to) = (at(&map, "ruined_watchtower"), at(&map, "redfang_camp"));
    let first = find_path(&map, MovementMode::Walk, from, to).expect("path");
    assert_eq!(find_path(&map, MovementMode::Walk, from, to), Ok(first));
}
