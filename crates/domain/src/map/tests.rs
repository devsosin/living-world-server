use super::*;
use crate::ids::{LocationId, RegionId, RouteId};
use crate::time::{GameTime, Position};

fn region(id: &str) -> Region {
    Region {
        id: RegionId::new(id),
        name: id.to_string(),
        danger: 1,
        contested: false,
        area: vec![],
    }
}

fn location(id: &str, x: f64) -> Location {
    Location {
        id: LocationId::new(id),
        name: id.to_string(),
        region: RegionId::new("r"),
        kind: LocationKind::Wilderness,
        danger: 1,
        encounter_table: None,
        point: MapPoint { x, y: 0.0 },
    }
}

fn route(id: &str, a: &str, b: &str, minutes: u32) -> Route {
    Route {
        id: RouteId::new(id),
        a: LocationId::new(a),
        b: LocationId::new(b),
        distance_km: 1,
        duration_minutes: minutes,
        danger: 1,
        blocked: false,
    }
}

fn line_map() -> GameMap {
    GameMap {
        regions: vec![region("r")],
        locations: vec![location("a", 0.0), location("b", 10.0), location("c", 20.0)],
        routes: vec![route("ab", "a", "b", 30), route("bc", "b", "c", 30)],
        terrain: TerrainGrid::plain(),
    }
}

fn start() -> LocationId {
    LocationId::new("a")
}

#[test]
fn valid_map_passes() {
    assert_eq!(line_map().validate(&start()), Ok(()));
}

#[test]
fn disconnected_location_is_reported() {
    let mut map = line_map();
    map.locations.push(location("island", 50.0));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::Unreachable(LocationId::new("island")))
    );
}

#[test]
fn blocked_route_does_not_break_static_reachability() {
    let mut map = line_map();
    map.routes[1].blocked = true;
    assert_eq!(map.validate(&start()), Ok(()));
}

#[test]
fn route_with_missing_end_is_reported() {
    let mut map = line_map();
    map.routes.push(route("bx", "b", "ghost", 10));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::UnknownRouteEnd {
            route: RouteId::new("bx"),
            location: LocationId::new("ghost"),
        })
    );
}

#[test]
fn duplicate_ids_are_reported() {
    let mut map = line_map();
    map.locations.push(location("b", 5.0));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::DuplicateLocation(LocationId::new("b")))
    );
    let mut map = line_map();
    map.regions.push(region("r"));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::DuplicateRegion(RegionId::new("r")))
    );
    let mut map = line_map();
    map.routes.push(route("ab", "a", "c", 5));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::DuplicateRoute(RouteId::new("ab")))
    );
}

#[test]
fn unknown_region_loop_zero_duration_and_start_are_reported() {
    let mut map = line_map();
    map.locations[0].region = RegionId::new("nowhere");
    assert!(matches!(
        map.validate(&start()),
        Err(MapError::UnknownRegion { .. })
    ));
    let mut map = line_map();
    map.routes.push(route("aa", "a", "a", 5));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::RouteLoop(RouteId::new("aa")))
    );
    let mut map = line_map();
    map.routes[0].duration_minutes = 0;
    assert_eq!(
        map.validate(&start()),
        Err(MapError::ZeroDuration(RouteId::new("ab")))
    );
    assert_eq!(
        line_map().validate(&LocationId::new("nope")),
        Err(MapError::UnknownStart(LocationId::new("nope")))
    );
}

#[test]
fn neighbors_follow_routes_in_both_directions() {
    let map = line_map();
    let from = LocationId::new("b");
    let ends: Vec<_> = map
        .neighbors(&from)
        .map(|(_, end)| end.0.as_str())
        .collect();
    assert_eq!(ends, ["a", "c"]);
}

#[test]
fn point_on_route_is_interpolated_by_elapsed_time() {
    let map = line_map();
    let moving = Position::OnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("a"),
        to: LocationId::new("b"),
        departed_at: GameTime(1000),
    };
    let half = map.point_at(&moving, GameTime(1000 + 15 * 60)).unwrap();
    assert_eq!(half, MapPoint { x: 5.0, y: 0.0 });
    let before = map.point_at(&moving, GameTime(10)).unwrap();
    assert_eq!(before, MapPoint { x: 0.0, y: 0.0 });
    let after = map.point_at(&moving, GameTime(1000 + 10_000)).unwrap();
    assert_eq!(after, MapPoint { x: 10.0, y: 0.0 });
}

#[test]
fn point_on_route_works_in_reverse_and_rejects_mismatched_ends() {
    let map = line_map();
    let reverse = Position::OnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("b"),
        to: LocationId::new("a"),
        departed_at: GameTime(0),
    };
    assert_eq!(
        map.point_at(&reverse, GameTime(15 * 60)),
        Some(MapPoint { x: 5.0, y: 0.0 })
    );
    let wrong = Position::OnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("a"),
        to: LocationId::new("c"),
        departed_at: GameTime(0),
    };
    assert_eq!(map.point_at(&wrong, GameTime(0)), None);
}

#[test]
fn point_at_node_is_the_node_point() {
    let at = Position::AtNode {
        location: LocationId::new("c"),
    };
    assert_eq!(
        line_map().point_at(&at, GameTime(0)),
        Some(MapPoint { x: 20.0, y: 0.0 })
    );
}

#[test]
fn stopped_on_route_point_uses_traveled_seconds() {
    let map = line_map();
    let stopped = |traveled_seconds| Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("a"),
        to: LocationId::new("b"),
        traveled_seconds,
    };
    // 시계(now)와 무관하다.
    assert_eq!(
        map.point_at(&stopped(15 * 60), GameTime(0)),
        Some(MapPoint { x: 5.0, y: 0.0 })
    );
    assert_eq!(
        map.point_at(&stopped(99_999), GameTime(0)),
        Some(MapPoint { x: 10.0, y: 0.0 })
    );
    let wrong = Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("a"),
        to: LocationId::new("c"),
        traveled_seconds: 0,
    };
    assert_eq!(map.point_at(&wrong, GameTime(0)), None);
}

#[test]
fn locations_must_be_in_bounds_and_off_water() {
    let mut map = line_map();
    map.locations[1].point = MapPoint { x: 101.0, y: 0.0 };
    assert_eq!(
        map.validate(&start()),
        Err(MapError::LocationOutOfBounds(LocationId::new("b")))
    );
    let mut map = line_map();
    map.terrain.set(20, 0, Terrain::Water);
    assert_eq!(
        map.validate(&start()),
        Err(MapError::LocationOnWater(LocationId::new("c")))
    );
}

#[test]
fn region_at_falls_back_to_nearest_location_without_areas() {
    let map = line_map();
    let region = map.region_at(MapPoint { x: 7.0, y: 3.0 }).expect("region");
    assert_eq!(region.id, RegionId::new("r"));
}
