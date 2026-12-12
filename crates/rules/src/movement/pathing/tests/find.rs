use living_world_domain::map::{GameMap, Terrain};

use super::super::{MovementMode, PathError, find_path};
use super::fixture::{MapBuilder, point};

const WALK: MovementMode = MovementMode::Walk;

fn seconds(map: &GameMap, a: (f64, f64), b: (f64, f64)) -> u64 {
    find_path(map, WALK, point(a.0, a.1), point(b.0, b.1))
        .expect("path")
        .total_seconds()
}

#[test]
fn road_of_4_km_takes_one_game_hour() {
    let map = MapBuilder::new()
        .road(point(10.0, 50.0), point(14.0, 50.0), false)
        .build();
    let path = find_path(&map, WALK, point(10.0, 50.0), point(14.0, 50.0)).expect("path");
    assert_eq!(path.total_seconds(), 3600);
    assert_eq!(path.points.len(), 2);
    assert_eq!(path.mode, WALK);
}

#[test]
fn off_road_terrain_times_for_4_km_are_hand_checked() {
    // 시간 = 4 km ÷ (4 km/h × 배율).
    let cases = [
        (Terrain::Plain, 5143),      // 4/2.8 h
        (Terrain::Forest, 7200),     // 4/2.0 h
        (Terrain::Hills, 7200),      // 4/2.0 h
        (Terrain::Swamp, 10286),     // 4/1.4 h
        (Terrain::Mountains, 12000), // 4/1.2 h
    ];
    for (terrain, expected) in cases {
        let map = MapBuilder::new().paint(terrain, [0, 99], [0, 99]).build();
        assert_eq!(
            seconds(&map, (10.5, 50.5), (14.5, 50.5)),
            expected,
            "{terrain:?}"
        );
    }
}

#[test]
fn diagonal_plain_path_is_one_segment() {
    let map = MapBuilder::new().build();
    let path = find_path(&map, WALK, point(10.5, 10.5), point(20.5, 20.5)).expect("path");
    assert_eq!(path.points.len(), 2);
    // 10√2 km ÷ 2.8 km/h = 18182.8 s
    assert!(path.total_seconds().abs_diff(18183) <= 1);
}

#[test]
fn road_is_faster_than_off_road() {
    let off_road = MapBuilder::new().build();
    let on_road = MapBuilder::new()
        .road(point(10.0, 50.0), point(14.0, 50.0), false)
        .build();
    let a = (10.0, 50.0);
    let b = (14.0, 50.0);
    assert!(seconds(&on_road, a, b) < seconds(&off_road, a, b));
}

#[test]
fn road_detour_beats_straight_off_road_line() {
    // 도로는 L 자(60 km = 15 h), 직선 평지는 42.4 km ÷ 2.8 = 15.15 h.
    let map = MapBuilder::new()
        .road(point(10.0, 10.0), point(40.0, 10.0), false)
        .road(point(40.0, 10.0), point(40.0, 40.0), false)
        .build();
    let straight = (point(10.0, 10.0).distance(point(40.0, 40.0)) / 2.8 * 3600.0) as u64;
    let via_road = seconds(&map, (10.0, 10.0), (40.0, 40.0));
    assert!(via_road < straight, "{via_road} < {straight}");
    assert!(via_road <= 15 * 3600 + 5, "도로 L 자 이하 {via_road}");
}

#[test]
fn blocked_road_falls_back_to_terrain_multiplier() {
    let map = MapBuilder::new()
        .road(point(10.0, 50.0), point(14.0, 50.0), true)
        .build();
    assert_eq!(seconds(&map, (10.0, 50.0), (14.0, 50.0)), 5143);
}

#[test]
fn path_detours_around_water() {
    let map = MapBuilder::new()
        .paint(Terrain::Water, [20, 21], [0, 79])
        .build();
    let path = find_path(&map, WALK, point(10.5, 40.5), point(30.5, 40.5)).expect("path");
    assert!(path.points.iter().any(|p| p.y >= 80.0), "{:?}", path.points);
    assert!(path.total_seconds() > seconds(&MapBuilder::new().build(), (10.5, 40.5), (30.5, 40.5)));
    // 강 한가운데를 지나는 점이 없다.
    assert!(
        path.points
            .iter()
            .all(|p| !(20.0..22.0).contains(&p.x) || p.y >= 80.0)
    );
}

#[test]
fn road_bridge_crosses_water() {
    let map = MapBuilder::new()
        .paint(Terrain::Water, [20, 21], [0, 99])
        .road(point(10.0, 40.0), point(30.0, 40.0), false)
        .build();
    assert_eq!(seconds(&map, (10.0, 40.0), (30.0, 40.0)), 5 * 3600);
}

#[test]
fn walled_off_goal_is_unreachable() {
    let map = MapBuilder::new()
        .paint(Terrain::Water, [20, 21], [0, 99])
        .build();
    let result = find_path(&map, WALK, point(10.5, 40.5), point(30.5, 40.5));
    assert_eq!(result, Err(PathError::Unreachable));
}

#[test]
fn invalid_endpoints_are_rejected() {
    let map = MapBuilder::new()
        .paint(Terrain::Water, [50, 55], [50, 55])
        .build();
    assert_eq!(
        find_path(&map, WALK, point(10.0, 10.0), point(101.0, 5.0)),
        Err(PathError::OutOfBounds(point(101.0, 5.0)))
    );
    assert_eq!(
        find_path(&map, WALK, point(52.0, 52.0), point(10.0, 10.0)),
        Err(PathError::Impassable(point(52.0, 52.0)))
    );
}

#[test]
fn same_point_is_a_zero_path() {
    let map = MapBuilder::new().build();
    let path = find_path(&map, WALK, point(5.5, 5.5), point(5.5, 5.5)).expect("path");
    assert_eq!(path.total_seconds(), 0);
    assert!(path.segments.is_empty());
}

#[test]
fn same_input_gives_same_path() {
    let map = MapBuilder::new()
        .paint(Terrain::Forest, [30, 60], [30, 60])
        .paint(Terrain::Water, [45, 46], [20, 70])
        .road(point(10.0, 10.0), point(25.0, 12.0), false)
        .build();
    let first = find_path(&map, WALK, point(11.0, 11.0), point(80.0, 80.0)).expect("path");
    for _ in 0..3 {
        assert_eq!(
            find_path(&map, WALK, point(11.0, 11.0), point(80.0, 80.0)),
            Ok(first.clone())
        );
    }
}

#[test]
fn forest_is_avoided_when_going_around_is_faster() {
    // 얇은 숲 띠(0.5배)를 가로지르는 것보다 돌아가는 것이 이득이 되는 큰 늪(0.35배).
    let map = MapBuilder::new()
        .paint(Terrain::Swamp, [40, 60], [0, 99])
        .paint(Terrain::Plain, [40, 60], [45, 55])
        .build();
    let path = find_path(&map, WALK, point(10.5, 50.5), point(90.5, 50.5)).expect("path");
    assert_eq!(
        path.points.len(),
        2,
        "평지 통로를 일직선으로 {:?}",
        path.points
    );
}
