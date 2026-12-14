use std::time::{Duration, Instant};

use living_world_domain::map::Terrain;

use super::*;
use crate::random::SeededRandom;

fn run(seed: u64, orders: WarOrders) -> (WarState, Vec<WarReport>) {
    let mut rng = SeededRandom::new(seed);
    let mut state = border_war();
    let mut reports = Vec::new();
    while !state.is_over() {
        let (next, report) = step(&state, &orders, &mut rng);
        state = next;
        reports.push(report);
    }
    (state, reports)
}

#[test]
fn same_state_orders_and_seed_give_the_same_war() {
    let a = run(5, WarOrders::default());
    let b = run(5, WarOrders::default());
    assert_eq!(a, b);
}

#[test]
fn different_seeds_can_differ_but_stay_in_bounds() {
    let reports: Vec<_> = (0..20)
        .map(|seed| run(seed, WarOrders::default()))
        .collect();
    assert!(reports.windows(2).any(|pair| pair[0].1 != pair[1].1));
    for (state, reports) in reports {
        assert!(state.is_over());
        assert!(reports.len() <= MAX_PHASES as usize);
        assert!((0..=FRONT_MAX).contains(&state.front));
    }
}

#[test]
fn step_does_not_touch_its_input_and_an_ended_war_stays_ended() {
    let state = border_war();
    let snapshot = state.clone();
    let (next, _) = step(&state, &WarOrders::default(), &mut SeededRandom::new(1));
    assert_eq!(state, snapshot);
    assert_eq!(next.phase, 1);

    let (ended, _) = run(1, WarOrders::default());
    let mut rng = SeededRandom::new(1);
    let before = rng.clone().state();
    let (again, report) = step(&ended, &WarOrders::default(), &mut rng);
    assert_eq!(again, ended);
    assert_eq!(report.status, WarStatus::Ended);
    assert_eq!(rng.state(), before, "끝난 전쟁은 난수를 쓰지 않는다");
}

#[test]
fn a_phase_with_thousands_of_troops_is_fast() {
    // 측정만: 분대 2000 개(각 5명)씩 만 명 규모여도 한 단계가 짧다 (디버그 빌드 기준 넉넉한 상한).
    let squads = |name: &str| side(name, &vec![(UnitClass::Infantry, 5); 2_000]);
    let state = WarState::new(squads("a"), squads("b"), Terrain::Plain);
    let started = Instant::now();
    let (next, _) = step(&state, &WarOrders::default(), &mut SeededRandom::new(1));
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(next.phase, 1);
}
