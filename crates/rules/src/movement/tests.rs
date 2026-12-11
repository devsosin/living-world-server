use living_world_domain::ids::{EncounterTableId, RouteId};
use living_world_domain::time::{GameTime, Position};

use super::*;
use crate::random::{RandomSource, SeededRandom};
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const T0: GameTime = GameTime(1_000);

fn plan_ab() -> MovePlan {
    let map = line_map();
    plan_move(&map, &character_at("a"), Engagement::Free, &loc("b"), T0).unwrap()
}

#[test]
fn adjacent_move_has_duration_and_arrival_time() {
    let plan = plan_ab();
    assert_eq!(plan.duration_minutes, 30);
    assert_eq!(plan.arrives_at, GameTime(1_000 + 30 * 60));
    assert_eq!(plan.arrival_danger, 3);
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
    assert_eq!(plan.route, RouteId::new("ab"));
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
    let start = position_at(&plan, T0);
    assert_eq!(
        (start.fraction, start.point.x, start.arrived),
        (0.0, 0.0, false)
    );
    let mid = position_at(&plan, GameTime(1_000 + 15 * 60));
    assert_eq!((mid.fraction, mid.point.x, mid.arrived), (0.5, 5.0, false));
    let end = position_at(&plan, plan.arrives_at);
    assert_eq!((end.fraction, end.point.x, end.arrived), (1.0, 10.0, true));
    let late = position_at(&plan, GameTime(999_999));
    assert_eq!((late.fraction, late.arrived), (1.0, true));
    assert_eq!(position_at(&plan, GameTime(0)).fraction, 0.0);
}

#[test]
fn cancel_stops_at_interpolated_point_on_the_route() {
    let plan = plan_ab();
    let outcome = cancel(&plan, GameTime(1_000 + 10 * 60)).unwrap();
    assert_eq!(outcome.elapsed_seconds, 600);
    assert!((outcome.stopped.fraction - 1.0 / 3.0).abs() < 1e-9);
    assert!((outcome.stopped.point.x - 10.0 / 3.0).abs() < 1e-9);
    assert_eq!(
        (outcome.route, outcome.from, outcome.to),
        (RouteId::new("ab"), loc("a"), loc("b"))
    );
}

#[test]
fn cancel_after_arrival_time_is_rejected() {
    let plan = plan_ab();
    assert_eq!(
        cancel(&plan, plan.arrives_at).unwrap_err(),
        MoveError::AlreadyArrived
    );
}

#[test]
fn current_move_rebuilds_plan_from_position() {
    let map = line_map();
    let plan = plan_ab();
    assert_eq!(current_move(&map, &plan.position()).unwrap(), plan);
    let at_node = Position::AtNode { location: loc("a") };
    assert_eq!(
        current_move(&map, &at_node).unwrap_err(),
        MoveError::NotMoving
    );
    let broken = Position::OnRoute {
        route: RouteId::new("ab"),
        from: loc("a"),
        to: loc("c"),
        departed_at: T0,
    };
    assert_eq!(
        current_move(&map, &broken).unwrap_err(),
        MoveError::InconsistentPosition
    );
}

#[test]
fn encounter_roll_is_reproducible_with_a_fixed_seed() {
    let plan = plan_ab();
    let run = |seed| {
        let mut rng = SeededRandom::new(seed);
        (0..32)
            .map(|_| roll_encounter(&plan, &mut rng))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7));
    let hits = run(7).into_iter().flatten().count();
    assert!(
        hits > 0 && hits < 32,
        "30% chance should mix hits and misses"
    );
    assert!(
        run(7)
            .into_iter()
            .flatten()
            .all(|t| t == EncounterTableId::new("woods"))
    );
}

#[test]
fn encounter_follows_the_unit_roll_against_the_chance() {
    struct Fixed(f64);
    impl RandomSource for Fixed {
        fn next_unit(&mut self) -> f64 {
            self.0
        }
    }
    let plan = plan_ab(); // 위험도 3 → 30%
    assert!(roll_encounter(&plan, &mut Fixed(0.29)).is_some());
    assert!(roll_encounter(&plan, &mut Fixed(0.30)).is_none());
}

#[test]
fn no_encounter_table_means_no_encounter_and_no_roll() {
    let map = line_map();
    let plan = plan_move(&map, &character_at("b"), Engagement::Free, &loc("a"), T0).unwrap();
    let mut rng = SeededRandom::new(1);
    assert_eq!(roll_encounter(&plan, &mut rng), None);
    let mut untouched = SeededRandom::new(1);
    assert_eq!(rng.next_unit(), untouched.next_unit());
}
