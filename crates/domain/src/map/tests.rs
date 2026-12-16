use super::*;
use crate::ids::{LocationId, RegionId, RouteId};

fn region(id: &str) -> Region {
    Region {
        id: RegionId::new(id),
        name: id.to_string(),
        danger: 1,
        contested: false,
        kingdom: false,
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

fn route(id: &str, a: &str, b: &str) -> Route {
    Route {
        id: RouteId::new(id),
        a: LocationId::new(a),
        b: LocationId::new(b),
        danger: 1,
        blocked: false,
    }
}

fn line_map() -> GameMap {
    GameMap {
        regions: vec![region("r")],
        locations: vec![location("a", 0.0), location("b", 10.0), location("c", 20.0)],
        routes: vec![route("ab", "a", "b"), route("bc", "b", "c")],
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
    map.routes.push(route("bx", "b", "ghost"));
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
    map.routes.push(route("ab", "a", "c"));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::DuplicateRoute(RouteId::new("ab")))
    );
}

#[test]
fn unknown_region_loop_zero_length_and_start_are_reported() {
    let mut map = line_map();
    map.locations[0].region = RegionId::new("nowhere");
    assert!(matches!(
        map.validate(&start()),
        Err(MapError::UnknownRegion { .. })
    ));
    let mut map = line_map();
    map.routes.push(route("aa", "a", "a"));
    assert_eq!(
        map.validate(&start()),
        Err(MapError::RouteLoop(RouteId::new("aa")))
    );
    let mut map = line_map();
    map.locations[1].point = map.locations[0].point;
    assert_eq!(
        map.validate(&start()),
        Err(MapError::ZeroLength(RouteId::new("ab")))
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

#[test]
fn nearest_location_gives_the_closest_place_and_its_distance() {
    let map = line_map();
    let (place, distance) = map.nearest_location(MapPoint { x: 13.0, y: 4.0 }).unwrap();
    assert_eq!(place.id, LocationId::new("b"));
    assert!((distance - 5.0).abs() < 1e-9);
}

#[test]
fn nearest_location_of_an_empty_map_is_none() {
    let mut map = line_map();
    map.locations.clear();
    assert!(map.nearest_location(MapPoint { x: 1.0, y: 1.0 }).is_none());
}
