//! 큰 전투의 배치·도주·보상·틱 시간 (D-053, D-041 필드 48×32).

use std::time::{Duration, Instant};

use living_world_domain::unit::Tactic;

use super::fixtures::*;
use crate::battle::*;

/// 아군 `allied` 명(플레이어 포함) 대 적 `hostile` 마리.
fn crowd(allied: u64, hostile: u64) -> BattleSetup {
    let mut parts = vec![participant(1, Side::Allied, true, stats(120, 12, 8))];
    parts.extend((1..allied).map(|i| participant(10 + i, Side::Allied, false, stats(60, 9, 6))));
    parts.extend((0..hostile).map(|i| {
        let mut foe = participant(100 + i, Side::Hostile, false, stats(40, 9, 6));
        foe.bounty.experience = 30;
        foe.bounty.gold = 5;
        foe
    }));
    BattleSetup::new(BattleId(1), 7, parts)
}

#[test]
fn every_unit_starts_apart_inside_the_map_and_outside_the_flee_zone() {
    for (allied, hostile) in [(1, 1), (8, 8), (9, 9), (12, 12), (12, 20), (1, 12)] {
        let state = start_battle(crowd(allied, hostile)).unwrap();
        for unit in &state.units {
            assert!(
                !state.config.in_flee_zone(unit.position),
                "{allied}v{hostile}: {:?} 가 도주 구역에서 시작한다",
                unit.position
            );
        }
        for (i, a) in state.units.iter().enumerate() {
            for b in &state.units[i + 1..] {
                assert!(
                    a.position.distance(b.position) >= 2.0,
                    "{allied}v{hostile}: {:?} 와 {:?} 가 겹친다",
                    a.position,
                    b.position
                );
            }
        }
    }
}

#[test]
fn up_to_eight_per_side_keep_the_single_column() {
    let state = start_battle(crowd(8, 8)).unwrap();
    assert!(
        state
            .units
            .iter()
            .filter(|u| u.side == Side::Allied)
            .all(|u| u.position.x == 6.0)
    );
    assert!(
        state
            .units
            .iter()
            .filter(|u| u.side == Side::Hostile)
            .all(|u| u.position.x == 42.0)
    );
}

#[test]
fn a_big_fight_is_not_cut_short_at_the_first_tick() {
    let state = start_battle(crowd(12, 12)).unwrap();
    assert!(state.outcome.is_none());
}

#[test]
fn the_player_can_still_flee_from_a_big_group() {
    let mut state = start_battle(crowd(1, 6)).unwrap();
    state.units[0].position = Vec2::new(0.5, 16.0);
    step(&mut state, &[]).unwrap();
    assert_eq!(state.outcome, Some(BattleOutcome::Fled));
}

#[test]
fn defeating_every_foe_sums_the_bounties() {
    let mut setup = crowd(1, 3);
    setup.participants[0].stats = stats(10_000, 200, 100);
    // 도망치는 적을 쫓다 도주 구역에 들지 않게 모두 끝까지 싸운다.
    setup
        .participants
        .iter_mut()
        .for_each(|p| p.tactic = Tactic::Attack);
    let (state, _) = run(setup);
    let Some(BattleOutcome::Victory(reward)) = state.outcome else {
        panic!("{:?}", state.outcome);
    };
    assert_eq!((reward.experience, reward.gold), (90, 15));
}

/// 틱 한 번의 평균 처리 시간(마이크로초)을 낸다. 표 출력: `cargo test -p living-world-rules --release tick_time -- --ignored --nocapture`.
#[test]
#[ignore = "성능 측정용"]
fn print_tick_time() {
    for (allied, hostile) in [(1, 1), (6, 6), (12, 12), (12, 20)] {
        let mut total = Duration::ZERO;
        let mut ticks = 0u32;
        let mut worst = Duration::ZERO;
        for seed in 0..20 {
            let mut setup = crowd(allied, hostile);
            setup.seed = seed;
            let mut state = start_battle(setup).unwrap();
            while !state.is_finished() {
                let at = Instant::now();
                step(&mut state, &[]).unwrap();
                let spent = at.elapsed();
                total += spent;
                worst = worst.max(spent);
                ticks += 1;
            }
        }
        println!(
            "{allied}v{hostile}: 평균 {:.1}µs / 최대 {:.1}µs (틱 {ticks}개)",
            total.as_secs_f64() * 1e6 / f64::from(ticks),
            worst.as_secs_f64() * 1e6
        );
    }
}

#[test]
fn the_flee_zone_is_only_the_outer_strip_of_the_map() {
    let config = BattleConfig::default();
    assert!(config.in_flee_zone(Vec2::new(1.5, 16.0)));
    assert!(!config.in_flee_zone(Vec2::new(1.6, 16.0)));
    assert!(!config.in_flee_zone(Vec2::new(3.0, 16.0)));
    assert!(config.in_flee_zone(Vec2::new(24.0, 32.0 - 1.5)));
}
