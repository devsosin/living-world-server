//! 유닛별 이동 속도 (D-056): 속도 % 가 이동·도주·돌진 거리에 곱해진다.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;

fn speeds(fast: u32, slow: u32) -> BattleState {
    let mut parts = duel(stats(200, 5, 5), stats(200, 5, 5));
    parts.push(participant(3, Side::Hostile, false, stats(200, 5, 5)));
    let mut setup = BattleSetup::new(BattleId(1), 1, parts);
    setup.unit_speeds = vec![(EntityId(2), fast), (EntityId(3), slow)];
    start_battle(setup).unwrap()
}

fn travelled(state: &BattleState, id: u64, from: Vec2) -> f64 {
    let unit = state.units.iter().find(|u| u.id == EntityId(id)).unwrap();
    unit.position.distance(from)
}

#[test]
fn units_move_at_their_own_speed() {
    let mut state = speeds(150, 50);
    let starts: Vec<Vec2> = state.units.iter().map(|u| u.position).collect();
    step(&mut state, &[]).unwrap();
    let base = state.config.step_distance();
    assert!((travelled(&state, 1, starts[0]) - base).abs() < 1e-9);
    assert!((travelled(&state, 2, starts[1]) - base * 1.5).abs() < 1e-9);
    assert!((travelled(&state, 3, starts[2]) - base * 0.5).abs() < 1e-9);
}

#[test]
fn unlisted_units_move_at_the_base_speed() {
    let state = speeds(100, 100);
    assert!(state.units.iter().all(|u| u.speed_percent == 100));
    let setup = BattleSetup::new(BattleId(1), 1, duel(stats(50, 5, 5), stats(50, 5, 5)));
    assert!(
        start_battle(setup)
            .unwrap()
            .units
            .iter()
            .all(|u| u.speed_percent == 100)
    );
}

#[test]
fn fleeing_scales_with_speed() {
    let mut setup = BattleSetup::new(BattleId(1), 1, duel(stats(50, 5, 5), stats(50, 5, 5)));
    setup.unit_speeds = vec![(EntityId(2), 200)];
    let mut state = start_battle(setup).unwrap();
    state.units[1].fleeing = true;
    let start = state.units[1].position;
    step(&mut state, &[]).unwrap();
    let expected = state.config.flee_step_distance() * 2.0;
    assert!((travelled(&state, 2, start) - expected).abs() < 1e-9);
}

#[test]
fn faster_side_reaches_melee_first() {
    let ticks_to_first_attack = |speed: u32| {
        let mut setup = BattleSetup::new(BattleId(1), 1, duel(stats(500, 5, 5), stats(500, 5, 5)));
        setup.unit_speeds = vec![(EntityId(2), speed)];
        let (_, results) = run(setup);
        results
            .iter()
            .position(|r| {
                r.events.iter().any(|e| {
                    matches!(e, BattleEvent::Attacked { attacker, .. } if *attacker == EntityId(2))
                })
            })
            .unwrap()
    };
    assert!(ticks_to_first_attack(150) < ticks_to_first_attack(100));
    assert!(ticks_to_first_attack(100) < ticks_to_first_attack(60));
}
