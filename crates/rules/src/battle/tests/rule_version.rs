//! 규칙 버전 17(D-138)·18(능력치 전투 입력): 명중 비율식·피해 하한과, 16 이하 기록의 옛 식 유지.

use living_world_domain::attributes::Attributes;

use super::fixtures::{participant, stats};
use crate::battle::constants::{BASE_HIT_CHANCE, LEGACY_RULE_VERSION, RULE_VERSION};
use crate::battle::*;

fn with(attack: u32, defense: u32, accuracy: u32, evasion: u32) -> Attributes {
    Attributes {
        attack,
        defense,
        accuracy,
        evasion,
        ..stats(100, 0, 0)
    }
}

fn percent(version: u32, accuracy: u32, evasion: u32) -> f64 {
    let chance = hit_chance_at(
        version,
        BASE_HIT_CHANCE,
        &with(0, 0, accuracy, 0),
        &with(0, 0, 0, evasion),
    );
    (chance * 1000.0).round() / 10.0
}

#[test]
fn the_current_version_is_27_and_the_legacy_boundary_is_16() {
    assert_eq!((RULE_VERSION, LEGACY_RULE_VERSION), (28, 16));
    assert_eq!(BattleConfig::default().rule_version, RULE_VERSION);
}

#[test]
fn hit_chance_is_a_ratio_from_version_17_and_linear_before() {
    // design/33 "명중 확률(D-138)" 의 예시 값.
    assert_eq!(percent(17, 14, 12), 77.2);
    assert_eq!(percent(17, 26, 6), 94.2);
    assert_eq!(percent(17, 1000, 500), 91.4);
    assert_eq!(percent(17, 100, 1000), 34.8);
    assert_eq!(percent(17, 40, 40), 75.0, "같은 값이면 언제나 기본값");
    assert_eq!(percent(17, 100_000, 0), 95.0);
    // 옛 식은 점수 1 당 1%p.
    assert_eq!(percent(16, 14, 12), 77.0);
    assert_eq!(percent(16, 26, 6), 95.0);
    assert_eq!(percent(16, 100, 1000), 5.0);
    assert_eq!(percent(15, 14, 12), 77.0, "16 이하는 모두 옛 식");
}

#[test]
fn damage_has_a_floor_of_twenty_percent_of_the_attack_from_version_17() {
    let (attacker, defender) = (with(100, 0, 0, 0), with(0, 95, 0, 0));
    assert_eq!(damage_at(16, &attacker, &defender), 5);
    assert_eq!(damage_at(17, &attacker, &defender), 20);
    let armored = with(0, 500, 0, 0);
    assert_eq!(damage_at(17, &attacker, &armored), 20);
    assert_eq!(damage_at(16, &attacker, &armored), 1);
    assert_eq!(damage_at(17, &with(3, 0, 0, 0), &armored), 1, "최소 피해 1");
    // 낮은 수치에서는 옛 값과 같다 (공격 10 · 방어 2 → 8).
    assert_eq!(damage_at(17, &with(10, 0, 0, 0), &with(0, 2, 0, 0)), 8);
    assert_eq!(damage_at(16, &with(10, 0, 0, 0), &with(0, 2, 0, 0)), 8);
}

#[test]
fn skills_follow_the_same_floor_with_their_power() {
    let (attacker, defender) = (with(50, 0, 0, 0), with(0, 90, 0, 0));
    // 위력 200% → 100, 방어 90 → 10, 하한 20.
    assert_eq!(strike_damage_at(16, &attacker, &defender, 200), 10);
    assert_eq!(strike_damage_at(17, &attacker, &defender, 200), 20);
}

#[test]
fn a_config_without_a_rule_version_reads_as_the_legacy_version() {
    let mut value = serde_json::to_value(BattleConfig::default()).unwrap();
    value.as_object_mut().unwrap().remove("rule_version");
    let old: BattleConfig = serde_json::from_value(value).unwrap();
    assert_eq!(old.rule_version, LEGACY_RULE_VERSION);
}

#[test]
fn a_battle_starts_with_the_version_of_its_config_and_both_replay() {
    for version in [LEGACY_RULE_VERSION, 17, 18, 20, 21, 22, RULE_VERSION] {
        let participants = vec![
            participant(1, Side::Allied, true, stats(60, 9, 6)),
            participant(2, Side::Hostile, false, stats(60, 9, 6)),
        ];
        let mut setup = BattleSetup::new(BattleId(1), 5, participants);
        setup.config.rule_version = version;
        let state = start_battle(setup.clone()).unwrap();
        assert_eq!(state.rule_version(), version);
        let (first, ticks_a) = replay(setup.clone(), &[]).unwrap();
        let (second, ticks_b) = replay(setup, &[]).unwrap();
        assert_eq!(first.rule_version(), version);
        assert_eq!(ticks_a.len(), ticks_b.len());
        assert_eq!(first.outcome, second.outcome);
    }
}

fn duel_with_combat(version: u32, combat: UnitCombat, seed: u64) -> (BattleState, Vec<TickResult>) {
    let mut setup = BattleSetup::new(
        BattleId(1),
        seed,
        super::fixtures::duel(stats(400, 12, 30), stats(400, 12, 30)),
    );
    setup.config.rule_version = version;
    setup.unit_combat = vec![(living_world_domain::EntityId(1), combat)];
    super::fixtures::run(setup)
}

fn crits_of_player(ticks: &[TickResult]) -> usize {
    ticks
        .iter()
        .flat_map(|t| &t.events)
        .filter(|e| matches!(e, BattleEvent::Attacked { attacker, critical: true, .. } if attacker.0 == 1))
        .count()
}

#[test]
fn stat_crit_is_a_version_18_input_and_default_input_changes_nothing() {
    let crit = UnitCombat {
        crit_basis_points: 4_500,
        ..UnitCombat::default()
    };
    let plain = duel_with_combat(18, UnitCombat::default(), 5).1;
    assert_eq!(crits_of_player(&plain), 0);
    let with_crit = duel_with_combat(18, crit, 5).1;
    assert!(crits_of_player(&with_crit) > 0);
    // 17 이하 기록은 같은 입력이 있어도 무시한다 (옛 재생 유지).
    let legacy = duel_with_combat(17, crit, 5);
    assert_eq!(crits_of_player(&legacy.1), 0);
    assert!(legacy.0.units.iter().all(|u| u.crit_basis_points == 0));
}

#[test]
fn attack_speed_accumulates_and_100_percent_matches_the_old_interval() {
    let attacks = |percent: u32| {
        let combat = UnitCombat {
            attack_speed_percent: percent,
            ..UnitCombat::default()
        };
        let (_, ticks) = duel_with_combat(18, combat, 7);
        ticks
            .iter()
            .flat_map(|t| &t.events)
            .filter(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if attacker.0 == 1))
            .count()
    };
    let (base, quick) = (attacks(100), attacks(125));
    assert!(quick > base, "{quick} <= {base}");
    // 누적: 125% 에서 대기 5틱은 4틱에 끝나고, 100% 는 5틱이다.
    let ticks_to_ready = |percent: u32| {
        let combat = UnitCombat {
            attack_speed_percent: percent,
            ..UnitCombat::default()
        };
        let mut state = duel_with_combat(18, combat, 1).0;
        let unit = &mut state.units[0];
        unit.attack_cooldown = 5;
        unit.attack_progress = 0;
        (1..)
            .find(|_| {
                unit.tick_attack_cooldown();
                unit.attack_cooldown == 0
            })
            .unwrap()
    };
    assert_eq!((ticks_to_ready(100), ticks_to_ready(125)), (5, 4));
    // 17 이하 기록은 속도 입력을 무시해 옛 간격 그대로다.
    let legacy = duel_with_combat(
        17,
        UnitCombat {
            attack_speed_percent: 125,
            ..UnitCombat::default()
        },
        7,
    );
    assert!(legacy.0.units.iter().all(|u| u.attack_speed_percent == 100));
}

fn with_ally_combat(version: u32) -> BattleState {
    let mut participants = super::fixtures::duel(stats(400, 12, 30), stats(400, 12, 30));
    participants.push(participant(3, Side::Allied, false, stats(400, 12, 30)));
    let mut setup = BattleSetup::new(BattleId(1), 5, participants);
    setup.config.rule_version = version;
    let combat = UnitCombat {
        crit_basis_points: 1_000,
        attack_speed_percent: 110,
    };
    setup.unit_combat = vec![
        (living_world_domain::EntityId(1), combat),
        (living_world_domain::EntityId(3), combat),
    ];
    start_battle(setup).unwrap()
}

#[test]
fn unit_stat_input_is_a_version_19_input_and_18_keeps_units_at_default() {
    let unit_of = |state: &BattleState| {
        let unit = state.units.iter().find(|u| u.id.0 == 3).unwrap();
        (unit.crit_basis_points, unit.attack_speed_percent)
    };
    let player_of = |state: &BattleState| {
        let unit = state.units.iter().find(|u| u.id.0 == 1).unwrap();
        (unit.crit_basis_points, unit.attack_speed_percent)
    };
    let v18 = with_ally_combat(18);
    assert_eq!(unit_of(&v18), (0, 100), "18 기록은 유닛을 0/100 으로 둔다");
    assert_eq!(player_of(&v18), (1_000, 110), "플레이어는 18 부터 읽는다");
    let v19 = with_ally_combat(19);
    assert_eq!(unit_of(&v19), (1_000, 110));
}

#[test]
fn every_replayable_version_still_replays_and_21_changes_only_the_stat_input() {
    use super::fixtures::{duel, run};
    use crate::battle::constants::REPLAYABLE_RULE_VERSIONS;
    assert_eq!(
        REPLAYABLE_RULE_VERSIONS,
        [16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28]
    );
    let outcome = |version: u32| {
        let mut setup =
            BattleSetup::new(BattleId(7), 7, duel(stats(120, 14, 20), stats(100, 12, 20)));
        setup.config.rule_version = version;
        let (state, ticks) = run(setup);
        (state.tick, state.outcome, ticks.len())
    };
    // 숨은 단련은 입력 능력치에만 들어가므로 같은 입력의 20 과 21 기록은 같은 결과다 (분기 없음).
    assert_eq!(outcome(20), outcome(21));
    for version in REPLAYABLE_RULE_VERSIONS {
        let (tick, finished, _) = outcome(version);
        assert!(tick > 0 && finished.is_some(), "{version}");
    }
}
