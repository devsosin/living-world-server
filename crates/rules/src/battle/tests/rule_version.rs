//! 규칙 버전 17(D-138): 명중 비율식·피해 하한과, 16 이하 기록의 옛 식 유지.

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
fn the_current_version_is_17_and_the_legacy_boundary_is_16() {
    assert_eq!((RULE_VERSION, LEGACY_RULE_VERSION), (17, 16));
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
    for version in [LEGACY_RULE_VERSION, RULE_VERSION] {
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
