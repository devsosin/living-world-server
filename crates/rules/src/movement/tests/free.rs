//! 지점 이동: 길찾기 계획, 정지 지점 좌표, 지점별 위험도·조우 테이블.

use living_world_domain::ids::{EncounterTableId, RouteId};
use living_world_domain::map::{MapPoint, Terrain};
use living_world_domain::time::{GameTime, Position};

use crate::movement::*;
use crate::random::RandomSource;
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const T0: GameTime = GameTime(1_000);
const WALK: MovementMode = MovementMode::Walk;

struct Fixed(f64);

impl RandomSource for Fixed {
    fn next_unit(&mut self) -> f64 {
        self.0
    }
}

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn free(from: &str, target: MapPoint) -> Result<Travel, MoveError> {
    plan_free_move(
        &line_map(),
        &character_at(from),
        Engagement::Free,
        target,
        WALK,
        T0,
    )
}

#[test]
fn road_destination_is_faster_than_the_same_distance_off_road() {
    let on_road = free("a", point(2.0, 0.0)).unwrap();
    assert_eq!(on_road.total_seconds(), 1_800);
    assert_eq!(on_road.kind, TravelKind::Free);
    assert_eq!(on_road.path.mode, WALK);
    let off_road = free("a", point(0.5, 2.0)).unwrap();
    assert!(off_road.path.total_distance_km() > 1.9);
    assert!(off_road.total_seconds() > on_road.total_seconds() * 4 / 5 * 11 / 10);
    assert_eq!(
        off_road.position(),
        Position::OnPath {
            departed_at: T0,
            to: point(0.5, 2.0)
        }
    );
}

#[test]
fn free_move_rejections() {
    assert_eq!(
        free("a", point(-1.0, 0.0)).unwrap_err(),
        MoveError::OutOfBounds
    );
    assert_eq!(
        free("a", point(0.0, 200.0)).unwrap_err(),
        MoveError::OutOfBounds
    );
    assert_eq!(
        free("a", point(0.0, 0.0)).unwrap_err(),
        MoveError::AlreadyThere
    );
    let mut map = line_map();
    map.terrain.set(50, 50, Terrain::Water);
    let target = point(50.5, 50.5);
    let blocked = plan_free_move(&map, &character_at("a"), Engagement::Free, target, WALK, T0);
    assert_eq!(blocked.unwrap_err(), MoveError::Unreachable);
    let combat = plan_free_move(
        &line_map(),
        &character_at("a"),
        Engagement::InCombat,
        point(5.0, 5.0),
        WALK,
        T0,
    );
    assert_eq!(combat.unwrap_err(), MoveError::InCombat);
}

#[test]
fn free_move_while_moving_is_rejected() {
    let moving = free("a", point(5.0, 5.0)).unwrap();
    let mut character = character_at("a");
    character.position = moving.position();
    let again = plan_free_move(
        &line_map(),
        &character,
        Engagement::Free,
        point(9.0, 9.0),
        WALK,
        T0,
    );
    assert_eq!(again.unwrap_err(), MoveError::AlreadyMoving);
}

#[test]
fn redirect_plans_from_the_interpolated_point() {
    let moving = free("a", point(0.0, 10.0)).unwrap();
    let mut character = character_at("a");
    character.position = moving.position();
    let now = GameTime(T0.0 + 600);
    let here = cancel(&moving, now).unwrap().point;
    let next = plan_redirect(
        &line_map(),
        &character,
        &moving,
        Engagement::Free,
        point(9.0, 9.0),
        WALK,
        now,
    )
    .unwrap();
    assert_eq!(next.departed_at, now);
    assert_eq!(next.path.points.first().copied(), Some(here));
    let after_arrival = GameTime(moving.arrives_at().0 + 1);
    let late = plan_redirect(
        &line_map(),
        &character,
        &moving,
        Engagement::Free,
        point(9.0, 9.0),
        WALK,
        after_arrival,
    );
    assert_eq!(late.unwrap_err(), MoveError::AlreadyArrived);
}

#[test]
fn cancelling_a_free_move_stops_at_the_interpolated_point() {
    let travel = free("a", point(0.0, 10.0)).unwrap();
    let outcome = cancel(&travel, GameTime(T0.0 + 600)).unwrap();
    assert_eq!(
        outcome.position,
        Position::AtPoint {
            point: outcome.point
        }
    );
    assert!(outcome.point.y > 0.0 && outcome.point.y < 10.0);
    assert_eq!(
        resting_point(&line_map(), &outcome.position),
        Some(outcome.point)
    );
}

#[test]
fn a_point_stop_is_the_new_start_and_cannot_walk_to_a_node_directly() {
    let map = line_map();
    let mut character = character_at("a");
    character.position = Position::AtPoint {
        point: point(3.0, 3.0),
    };
    let travel = plan_free_move(
        &map,
        &character,
        Engagement::Free,
        point(3.0, 9.0),
        WALK,
        T0,
    )
    .unwrap();
    assert_eq!(travel.path.points[0], point(3.0, 3.0));
    let node = plan_move(&map, &character, Engagement::Free, &loc("b"), T0);
    assert_eq!(node.unwrap_err(), MoveError::NotAtNode);
}

#[test]
fn free_move_from_a_stop_on_the_road_starts_at_the_interpolated_point() {
    let map = line_map();
    let mut character = character_at("a");
    character.position = Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: loc("a"),
        to: loc("b"),
        traveled_seconds: 900,
    };
    let travel = plan_free_move(
        &map,
        &character,
        Engagement::Free,
        point(1.0, 1.0),
        WALK,
        T0,
    )
    .unwrap();
    assert!((travel.path.points[0].x - 1.0).abs() < 1e-9);
}

#[test]
fn resting_point_covers_nodes_stops_and_rejects_moves_and_bad_data() {
    let map = line_map();
    let at = |position| resting_point(&map, &position);
    assert_eq!(
        at(Position::AtNode { location: loc("b") }),
        Some(point(2.0, 0.0))
    );
    let stopped = |to: &str, traveled_seconds| Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: loc("a"),
        to: loc(to),
        traveled_seconds,
    };
    assert_eq!(at(stopped("b", 900)), Some(point(1.0, 0.0)));
    assert_eq!(at(stopped("b", 99_999)), Some(point(2.0, 0.0)));
    assert_eq!(at(stopped("c", 0)), None);
    assert_eq!(at(free("a", point(5.0, 5.0)).unwrap().position()), None);
}

#[test]
fn danger_is_the_route_on_the_road_and_the_region_off_it() {
    let map = line_map();
    assert_eq!(danger_at(&map, point(1.0, 0.2)), 3);
    assert_eq!(danger_at(&map, point(1.0, 20.0)), 1);
    // 차단된 도로는 도로가 아니다.
    assert_eq!(danger_at(&map, point(3.0, 0.2)), 1);
}

#[test]
fn encounter_table_is_the_nearest_one_in_the_region() {
    let map = line_map();
    assert_eq!(
        encounter_table_at(&map, point(1.0, 20.0)),
        Some(EncounterTableId::new("woods"))
    );
}

#[test]
fn off_road_checkpoints_use_the_region_danger() {
    let map = line_map();
    let travel = free("a", point(0.0, 30.0)).unwrap();
    // 도로 칸을 벗어난 뒤의 판정: 지역 위험도 1 → 10%.
    let checkpoint = next_checkpoint(&travel, GameTime(T0.0 + 3_000)).unwrap();
    assert_eq!(checkpoint.elapsed_seconds, 3_600);
    assert!(roll_encounter(&map, &travel, &checkpoint, &mut Fixed(0.09)).is_some());
    assert!(roll_encounter(&map, &travel, &checkpoint, &mut Fixed(0.10)).is_none());
}
