//! 달리기: 수단별 이동 시간, 이동 중 토글, 스태미나 바닥 자동 전환 (D-005).

use living_world_domain::character::Stamina;
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position};

use crate::movement::*;
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const T0: GameTime = GameTime(1_000);
const WALK: MovementMode = MovementMode::Walk;
const RUN: MovementMode = MovementMode::Run;

fn at(seconds: u64) -> GameTime {
    GameTime(T0.0 + seconds)
}

fn free(mode: MovementMode, target: MapPoint, stamina: Option<Stamina>) -> Travel {
    let mut character = character_at("a");
    character.stamina = stamina;
    plan_free_move(&line_map(), &character, Engagement::Free, target, mode, T0).unwrap()
}

/// a 에서 b 까지 도로 2 km: 걷기 1800 초.
fn road(mode: MovementMode, stamina: Option<Stamina>) -> Travel {
    free(mode, MapPoint { x: 2.0, y: 0.0 }, stamina)
}

fn stamina(current: u32) -> Option<Stamina> {
    Some(Stamina { current, max: 100 })
}

fn near(a: MapPoint, b: MapPoint) -> bool {
    a.distance(b) < 1e-9
}

#[test]
fn travel_time_is_distance_over_speed_times_terrain_times_factor() {
    // 도로 2 km: 걷기 2 / 4 h = 1800 s, 달리기 2 / (4 × 1.5) h = 1200 s.
    assert_eq!(road(WALK, None).total_seconds(), 1_800);
    assert_eq!(road(RUN, None).total_seconds(), 1_200);
    assert_eq!(road_seconds(2.0, RUN), 1_200);
    assert_eq!(RUN.profile().speed_multiplier, RUN_SPEED_FACTOR);
}

#[test]
fn run_follows_the_same_path_with_terrain_rules_scaled_by_the_factor() {
    let target = MapPoint { x: 0.5, y: 2.0 };
    let walk = free(WALK, target, None);
    let run = free(RUN, target, None);
    assert_eq!(walk.path.points, run.path.points);
    assert_eq!(run.path.mode, RUN);
    let ratio = walk.total_seconds() as f64 / run.total_seconds() as f64;
    assert!((ratio - RUN_SPEED_FACTOR).abs() < 0.01, "{ratio}");
}

#[test]
fn same_input_gives_the_same_result() {
    let first = road(RUN, stamina(30));
    assert_eq!(first, road(RUN, stamina(30)));
    let toggled = first.with_mode(at(100), WALK).unwrap();
    assert_eq!(toggled, first.with_mode(at(100), WALK).unwrap());
}

#[test]
fn toggling_to_run_mid_move_recomputes_the_rest_without_repathing() {
    let walk = road(WALK, None);
    let run = walk.with_mode(at(900), RUN).unwrap();
    // 남은 절반(900 초치)을 1.5 배 빠르게: 900 + 600.
    assert_eq!(run.total_seconds(), 1_500);
    assert_eq!(run.arrives_at(), at(1_500));
    assert_eq!(run.path, walk.path);
    assert_eq!(run.mode_at(at(899)), WALK);
    assert_eq!(run.mode_at(at(900)), RUN);
    assert_eq!(
        run.mode_changes[0],
        ModeChange {
            at_seconds: 900,
            mode: RUN
        }
    );
}

#[test]
fn position_is_continuous_across_a_toggle() {
    let walk = road(WALK, None);
    let run = walk.with_mode(at(900), RUN).unwrap();
    assert!(near(walk.sample(at(900)).point, run.sample(at(900)).point));
    assert!(near(
        walk.sample(at(900)).point,
        MapPoint { x: 1.0, y: 0.0 }
    ));
    // 달리는 동안 1 초에 1.5 배 간다.
    let step = run.sample(at(901)).point.x - run.sample(at(900)).point.x;
    assert!((step - 2.0 / 1_800.0 * 1.5).abs() < 1e-9, "{step}");
    // 전환 전 시각은 그대로, 도착은 목적지.
    assert!(near(run.sample(at(450)).point, walk.sample(at(450)).point));
    assert!(run.sample(at(1_500)).arrived);
    assert!(near(run.sample(at(1_500)).point, run.destination()));
    assert!((run.fraction(at(900)) - 0.5).abs() < 1e-9);
}

#[test]
fn toggling_back_to_walk_slows_the_rest() {
    let run = road(RUN, stamina(100));
    assert_eq!(run.total_seconds(), 1_200);
    let walk = run.with_mode(at(300), WALK).unwrap();
    // 달린 300 초(1/4)에 남은 900 초치를 1.5 배 느리게: 300 + 1350.
    assert_eq!(walk.total_seconds(), 1_650);
    assert!(near(run.sample(at(300)).point, walk.sample(at(300)).point));
    assert_eq!(walk.next_mode_switch(at(300)), None);
}

#[test]
fn a_toggle_to_the_current_mode_changes_nothing() {
    let walk = road(WALK, None);
    assert_eq!(walk.with_mode(at(100), WALK).unwrap(), walk);
    let run = road(RUN, stamina(100));
    assert_eq!(run.with_mode(at(100), RUN).unwrap().total_seconds(), 1_200);
}

#[test]
fn toggle_after_arrival_is_rejected() {
    assert_eq!(
        road(WALK, None).with_mode(at(1_800), RUN),
        Err(MoveError::AlreadyArrived)
    );
}

#[test]
fn running_falls_back_to_walking_when_stamina_runs_out() {
    let travel = road(RUN, stamina(10));
    // 10 / (분당 2) = 5 분 = 300 초 달린 뒤 걷는다.
    assert_eq!(travel.next_mode_switch(T0), Some((at(300), WALK)));
    assert!(travel.stamina_at(at(300)).is_empty());
    assert_eq!(travel.mode_at(at(299)), RUN);
    assert_eq!(travel.mode_at(at(300)), WALK);
    // 달린 300 초는 도로 1/4 (0.5 km), 남은 900 초치는 걸어서 1350 초: 300 + 1350.
    assert_eq!(travel.total_seconds(), 1_650);
    assert!(near(
        travel.sample(at(300)).point,
        MapPoint { x: 0.5, y: 0.0 }
    ));
    // 걷는 동안 스태미나가 찬다 (분당 1).
    assert_eq!(travel.stamina_at(at(360)).current, 1);
}

#[test]
fn no_switch_when_the_stamina_lasts_to_the_destination() {
    let travel = road(RUN, stamina(100));
    assert!(travel.mode_changes.is_empty());
    assert_eq!(travel.next_mode_switch(T0), None);
    assert_eq!(travel.stamina_at(at(1_200)).current, 60);
}

#[test]
fn toggling_to_run_with_no_stamina_stays_walking() {
    let walk = road(WALK, stamina(0));
    let tried = walk.with_mode(at(30), RUN).unwrap();
    assert_eq!(tried, walk);
    assert_eq!(tried.mode_at(at(30)), WALK);
    // 걸어서 회복한 뒤(600 초 = 10) 켜면 달리다 5분 뒤 다시 바닥난다.
    let rested = walk.with_mode(at(600), RUN).unwrap();
    assert_eq!(rested.mode_at(at(600)), RUN);
    assert_eq!(rested.next_mode_switch(at(600)), Some((at(900), WALK)));
}

#[test]
fn planning_a_run_with_no_stamina_walks_from_the_start() {
    let travel = road(RUN, stamina(0));
    assert_eq!(travel.mode_at(T0), WALK);
    assert_eq!(travel.total_seconds(), 1_800);
}

#[test]
fn exhaustion_is_replanned_from_a_later_toggle() {
    let travel = road(RUN, stamina(10));
    let again = travel.with_mode(at(100), RUN).unwrap();
    // 100 초 뒤 스태미나는 10 - 3 = 7: 남은 달리기 210 초 → 같은 300 초에 바닥.
    assert_eq!(again.next_mode_switch(at(100)), Some((at(310), WALK)));
    assert!(again.stamina_at(at(310)).is_empty());
}

#[test]
fn cancel_after_a_toggle_records_walk_seconds_for_resuming() {
    let map = line_map();
    let plan = plan_move(&map, &character_at("a"), Engagement::Free, &loc("b"), T0).unwrap();
    let run = plan.with_mode(at(600), RUN).unwrap();
    // 600 초 걷고 400 초 달림: 600 + 400 × 1.5 = 1200 걷기 초.
    let stop = cancel(&run, at(1_000)).unwrap();
    assert!(matches!(
        stop.position,
        Position::StoppedOnRoute {
            traveled_seconds: 1_200,
            ..
        }
    ));
    assert!(near(stop.point, run.sample(at(1_000)).point));
    assert!((stop.fraction - 1_200.0 / 1_800.0).abs() < 1e-9);
}

#[test]
fn checkpoints_follow_the_new_arrival_time() {
    let run = road(WALK, None).with_mode(at(900), RUN).unwrap();
    let last = arrival_checkpoint(&run).unwrap();
    assert_eq!(last.at, run.arrives_at());
    assert!(last.is_final);
    assert_eq!(next_checkpoint(&run, at(1_300)).unwrap().at, at(1_500));
}

#[test]
fn saved_travel_round_trips_and_old_saves_without_mode_fields_load() {
    let travel = road(WALK, None);
    let mut value = serde_json::to_value(&travel).unwrap();
    assert!(value.get("mode_changes").is_none());
    value.as_object_mut().unwrap().remove("start_stamina");
    let loaded: Travel = serde_json::from_value(value).unwrap();
    assert_eq!(loaded.total_seconds(), 1_800);
    assert_eq!(loaded.stamina_at(at(0)).current, 100);
    let exhausting = road(RUN, stamina(10));
    let back: Travel = serde_json::from_value(serde_json::to_value(&exhausting).unwrap()).unwrap();
    assert_eq!(back, exhausting);
}
