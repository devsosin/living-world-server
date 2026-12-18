//! 아군 비플레이어 유닛의 도주 (D-158 A, 규칙 22): 겁 곱·상한 0.09·부대 사기 보정.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::constants::{
    ALLY_FLEE_RULE_VERSION, FLEE_MAX_CHANCE_PER_TICK_ALLY, RULE_VERSION,
};
use crate::battle::*;

const UNIT: EntityId = EntityId(3);

const SEEDS: u64 = 300;

/// 플레이어·적 하나·아군 유닛 하나 (HP `hp`, 겁 `timidity`, 부대 평균 사기 `army_morale`).
fn with_ally(timidity: u32, hp: u32, army_morale: Option<u32>) -> BattleState {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Allied, false, stats(100, 1, 0)));
    p[2].hp = hp;
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.unit_temper = vec![(
        UNIT,
        Temper {
            timidity,
            provoked: false,
        },
    )];
    setup.army_morale = army_morale;
    start_battle(setup).unwrap()
}

fn chance(state: &BattleState) -> f64 {
    state.units[2].flee_chance(RULE_VERSION)
}

#[test]
fn the_start_threshold_is_still_the_players_retreat_policy() {
    // 균형 정책의 임계는 20%.
    assert_eq!(chance(&with_ally(50, 20, None)), 0.0);
    assert!(chance(&with_ally(50, 19, None)) > 0.0);
    let mut state = with_ally(50, 1, None);
    state.units[2].policy.retreat_below = 0.0;
    assert_eq!(chance(&state), 0.0, "공격 정책은 도주하지 않는다");
}

#[test]
fn the_chance_scales_with_timidity_and_is_capped_at_nine_percent() {
    let at = |timidity| chance(&with_ally(timidity, 1, None));
    assert_eq!(at(0), 0.0);
    assert!(at(20) < at(50) && at(50) < at(80));
    assert!(at(1000) <= FLEE_MAX_CHANCE_PER_TICK_ALLY + 1e-12);
    assert!(at(1000) > constants::FLEE_MAX_CHANCE_PER_TICK_V20);
}

#[test]
fn a_low_army_morale_raises_and_a_high_one_lowers_the_chance() {
    let at = |morale| chance(&with_ally(50, 5, Some(morale)));
    let base = at(60);
    assert!((chance(&with_ally(50, 5, None)) - base).abs() < 1e-12);
    assert!((at(20) / base - 1.4).abs() < 1e-9);
    assert!((at(100) / base - 0.7).abs() < 1e-9);
    assert!((at(0) - at(20)).abs() < 1e-12, "보정은 1.4 에서 멈춘다");
}

#[test]
fn old_versions_keep_the_old_ally_formula() {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Allied, false, stats(100, 1, 0)));
    p[2].hp = 5;
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.config.rule_version = ALLY_FLEE_RULE_VERSION - 1;
    setup.unit_temper = vec![(
        UNIT,
        Temper {
            timidity: 0,
            provoked: false,
        },
    )];
    setup.army_morale = Some(0);
    let state = start_battle(setup).unwrap();
    assert!(state.units[2].flee_chance(ALLY_FLEE_RULE_VERSION - 1) > 0.0);
    assert_eq!(state.units[2].flee_scale, 1.0);
}

/// 플레이어 + 아군 둘(HP 60) 대 늑대 셋. (아군 이탈%, 아군 사망%, 승리%) 를 낸다.
fn skirmish(version: u32, timidity: u32, army_morale: u32) -> (f64, f64, f64) {
    let (mut fled, mut died, mut won) = (0u64, 0u64, 0u64);
    for seed in 0..SEEDS {
        let mut p = vec![
            participant(1, Side::Allied, true, stats(150, 9, 6)),
            participant(10, Side::Allied, false, stats(60, 9, 5)),
            participant(11, Side::Allied, false, stats(60, 9, 5)),
        ];
        p.extend((20..23).map(|id| participant(id, Side::Hostile, false, stats(45, 9, 5))));
        let mut setup = BattleSetup::new(BattleId(seed), seed, p);
        setup.config.rule_version = version;
        setup.unit_temper = [10, 11]
            .map(|id| {
                (
                    EntityId(id),
                    Temper {
                        timidity,
                        provoked: false,
                    },
                )
            })
            .to_vec();
        setup.army_morale = Some(army_morale);
        let (state, ticks) = run(setup);
        let records = &ticks.last().unwrap().records;
        fled += records[1..3].iter().filter(|r| r.withdrawn).count() as u64;
        died += state.units[1..3].iter().filter(|u| u.hp == 0).count() as u64;
        won += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
    }
    let per_ally = (SEEDS * 2) as f64 / 100.0;
    (
        fled as f64 / per_ally,
        died as f64 / per_ally,
        won as f64 * 100.0 / SEEDS as f64,
    )
}

#[test]
#[ignore = "밸런스 표 출력용: cargo test -p living-world-rules ally_flee -- --ignored --nocapture"]
fn print_ally_flee_table() {
    println!("version timidity army_morale ally_fled% ally_dead% victory%");
    let old = skirmish(ALLY_FLEE_RULE_VERSION - 1, 50, 60);
    println!(
        "21 (old formula) - - {:.1} {:.1} {:.1}",
        old.0, old.1, old.2
    );
    for timidity in [20, 50, 80] {
        for morale in [30, 60, 90] {
            let r = skirmish(RULE_VERSION, timidity, morale);
            println!("22 {timidity} {morale} {:.1} {:.1} {:.1}", r.0, r.1, r.2);
        }
    }
}

/// 통솔 도주 보정 입력 `scale` 을 실은 아군 유닛의 `flee_scale` (규칙 버전 `version`).
fn leadership_scale(version: u32, scale: Option<f64>) -> f64 {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Allied, false, stats(100, 1, 0)));
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.config.rule_version = version;
    setup.unit_leadership_flee = scale.map(|scale| (UNIT, scale)).into_iter().collect();
    start_battle(setup).unwrap().units[2].flee_scale
}

#[test]
fn the_leadership_flee_scale_is_read_from_27_and_ignored_before() {
    use crate::battle::constants::LEADERSHIP_RULE_VERSION;
    assert_eq!(LEADERSHIP_RULE_VERSION, 27);
    assert!((leadership_scale(27, Some(0.7)) - 0.7).abs() < 1e-12);
    assert!((leadership_scale(27, Some(1.3)) - 1.3).abs() < 1e-12);
    assert_eq!(leadership_scale(27, None), 1.0, "입력이 없으면 1");
    assert_eq!(
        leadership_scale(26, Some(0.5)),
        1.0,
        "26 이하는 입력을 무시"
    );
    assert_eq!(leadership_scale(22, Some(0.5)), 1.0);
}
