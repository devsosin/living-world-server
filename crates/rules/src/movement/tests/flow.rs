use living_world_domain::character::Character;
use living_world_domain::ids::RouteId;
use living_world_domain::time::{GameTime, Position};

use crate::movement::*;
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const T0: GameTime = GameTime(1_000);

fn plan_ab() -> Travel {
    let map = line_map();
    plan_move(&map, &character_at("a"), Engagement::Free, &loc("b"), T0).unwrap()
}

#[test]
fn adjacent_move_has_duration_and_arrival_time() {
    let plan = plan_ab();
    // 좌표 a(0)-b(2): 2 km ÷ 4 km/h = 30분, 시간은 좌표에서 파생한다.
    assert_eq!(plan.total_seconds(), 30 * 60);
    assert_eq!(plan.arrives_at(), GameTime(1_000 + 30 * 60));
    assert_eq!(plan.path.total_distance_km(), 2.0);
    assert_eq!(
        plan.position(),
        Position::OnRoute {
            route: RouteId::new("ab"),
            from: loc("a"),
            to: loc("b"),
            departed_at: T0,
        }
    );
}

#[test]
fn route_is_adjacent_in_both_directions() {
    let map = line_map();
    let plan = plan_move(&map, &character_at("b"), Engagement::Free, &loc("a"), T0).unwrap();
    assert!(matches!(&plan.kind, TravelKind::Route { route, .. } if *route == RouteId::new("ab")));
}

#[test]
fn non_adjacent_blocked_same_and_unknown_are_rejected() {
    let map = line_map();
    let go = |from: &str, to: &str| {
        plan_move(&map, &character_at(from), Engagement::Free, &loc(to), T0).unwrap_err()
    };
    assert_eq!(
        go("a", "c"),
        MoveError::NotAdjacent {
            from: loc("a"),
            to: loc("c")
        }
    );
    assert_eq!(go("b", "c"), MoveError::RouteBlocked(RouteId::new("bc")));
    assert_eq!(go("a", "a"), MoveError::SameLocation(loc("a")));
    assert_eq!(go("a", "zzz"), MoveError::UnknownLocation(loc("zzz")));
}

#[test]
fn move_in_combat_is_rejected() {
    let map = line_map();
    let err = plan_move(
        &map,
        &character_at("a"),
        Engagement::InCombat,
        &loc("b"),
        T0,
    );
    assert_eq!(err.unwrap_err(), MoveError::InCombat);
}

#[test]
fn new_move_while_moving_is_rejected() {
    let map = line_map();
    let mut character = character_at("a");
    character.position = plan_ab().position();
    let err = plan_move(&map, &character, Engagement::Free, &loc("a"), T0);
    assert_eq!(err.unwrap_err(), MoveError::AlreadyMoving);
}

#[test]
fn progress_interpolates_start_middle_and_arrival() {
    let plan = plan_ab();
    let start = plan.sample(T0);
    assert_eq!(
        (plan.fraction(T0), start.point.x, start.arrived),
        (0.0, 0.0, false)
    );
    let half = GameTime(1_000 + 15 * 60);
    let mid = plan.sample(half);
    assert_eq!(
        (plan.fraction(half), mid.point.x, mid.arrived),
        (0.5, 1.0, false)
    );
    let end = plan.sample(plan.arrives_at());
    assert_eq!(
        (plan.fraction(plan.arrives_at()), end.point.x, end.arrived),
        (1.0, 2.0, true)
    );
    let late = GameTime(999_999);
    assert_eq!(
        (plan.fraction(late), plan.sample(late).arrived),
        (1.0, true)
    );
    assert_eq!(plan.fraction(GameTime(0)), 0.0);
}

#[test]
fn cancel_stops_at_interpolated_point_on_the_route() {
    let plan = plan_ab();
    let outcome = cancel(&plan, GameTime(1_000 + 10 * 60)).unwrap();
    assert_eq!(outcome.elapsed_seconds, 600);
    assert!((outcome.fraction - 1.0 / 3.0).abs() < 1e-9);
    assert!((outcome.point.x - 2.0 / 3.0).abs() < 1e-9);
    assert_eq!(
        outcome.position,
        Position::StoppedOnRoute {
            route: RouteId::new("ab"),
            from: loc("a"),
            to: loc("b"),
            traveled_seconds: 600,
        }
    );
}

#[test]
fn cancel_after_arrival_time_is_rejected() {
    let plan = plan_ab();
    assert_eq!(
        cancel(&plan, plan.arrives_at()).unwrap_err(),
        MoveError::AlreadyArrived
    );
}

fn stopped_after(seconds: u64) -> Position {
    let plan = plan_ab();
    cancel(&plan, GameTime(T0.0 + seconds)).unwrap().position
}

fn character_stopped(position: Position) -> Character {
    let mut character = character_at("a");
    character.position = position;
    character
}

#[test]
fn cancel_outcome_becomes_a_stopped_position() {
    assert_eq!(
        stopped_after(600),
        Position::StoppedOnRoute {
            route: RouteId::new("ab"),
            from: loc("a"),
            to: loc("b"),
            traveled_seconds: 600,
        }
    );
}

#[test]
fn resume_toward_the_far_end_keeps_the_original_arrival_shape() {
    let map = line_map();
    let character = character_stopped(stopped_after(600));
    let now = GameTime(50_000);
    let plan = plan_move(&map, &character, Engagement::Free, &loc("b"), now).unwrap();
    assert!(
        matches!(&plan.kind, TravelKind::Route { from, to, .. } if (from, to) == (&loc("a"), &loc("b")))
    );
    assert_eq!(plan.departed_at, GameTime(50_000 - 600));
    assert_eq!(plan.arrives_at(), GameTime(50_000 + 20 * 60));
    // 가상 출발이라 지금 진행률은 취소 때와 같다.
    assert!((plan.fraction(now) - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn resume_toward_the_near_end_walks_back_the_traveled_part() {
    let map = line_map();
    let character = character_stopped(stopped_after(600));
    let now = GameTime(50_000);
    let plan = plan_move(&map, &character, Engagement::Free, &loc("a"), now).unwrap();
    assert!(
        matches!(&plan.kind, TravelKind::Route { from, to, .. } if (from, to) == (&loc("b"), &loc("a")))
    );
    assert_eq!(plan.arrives_at(), GameTime(50_000 + 10 * 60));
    assert!((plan.fraction(now) - 2.0 / 3.0).abs() < 1e-9);
    // 보간 좌표가 정지 지점과 이어진다.
    let stopped_point = resting_point(&map, &character.position).unwrap();
    assert!((plan.sample(now).point.x - stopped_point.x).abs() < 1e-9);
}

#[test]
fn resume_rejects_other_nodes_blocked_routes_and_bad_data() {
    let map = line_map();
    let character = character_stopped(stopped_after(600));
    let now = GameTime(50_000);
    assert_eq!(
        plan_move(&map, &character, Engagement::Free, &loc("c"), now).unwrap_err(),
        MoveError::NotAdjacent {
            from: loc("a"),
            to: loc("c")
        }
    );
    assert_eq!(
        plan_move(&map, &character, Engagement::Free, &loc("zz"), now).unwrap_err(),
        MoveError::UnknownLocation(loc("zz"))
    );
    assert_eq!(
        plan_move(&map, &character, Engagement::InCombat, &loc("a"), now).unwrap_err(),
        MoveError::InCombat
    );
    let blocked = Position::StoppedOnRoute {
        route: RouteId::new("bc"),
        from: loc("b"),
        to: loc("c"),
        traveled_seconds: 60,
    };
    assert_eq!(
        plan_move(
            &map,
            &character_stopped(blocked),
            Engagement::Free,
            &loc("c"),
            now
        )
        .unwrap_err(),
        MoveError::RouteBlocked(RouteId::new("bc"))
    );
    let broken = Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: loc("a"),
        to: loc("c"),
        traveled_seconds: 60,
    };
    assert_eq!(
        plan_move(
            &map,
            &character_stopped(broken),
            Engagement::Free,
            &loc("a"),
            now
        )
        .unwrap_err(),
        MoveError::InconsistentPosition
    );
    // 시계가 이미 간 시간보다 작으면 가상 출발 시각을 만들 수 없다.
    assert_eq!(
        plan_move(&map, &character, Engagement::Free, &loc("b"), GameTime(10)).unwrap_err(),
        MoveError::InconsistentPosition
    );
}
