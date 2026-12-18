//! 틱 안 행동 순서 (D-166 D, #472): 민첩(이동 속도) 순, 동률은 시드 해시, 25 이하는 목록 순서.

use living_world_domain::EntityId;
use living_world_domain::unit::Tactic;

use super::fixtures::*;
use crate::battle::constants::RULE_VERSION;
use crate::battle::*;

/// 붙어 선 두 유닛의 첫 틱에서 먼저 친 유닛의 id.
fn first_attacker(seed: u64, version: u32, speeds: &[(u64, u32)], flip: bool) -> u64 {
    let mut parts = duel(stats(500, 12, 40), stats(500, 12, 40));
    for p in &mut parts {
        p.tactic = Tactic::Attack;
    }
    if flip {
        parts.reverse();
    }
    let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
    setup.config.rule_version = version;
    setup.unit_speeds = speeds.iter().map(|(id, s)| (EntityId(*id), *s)).collect();
    let mut state = start_battle(setup).unwrap();
    let anchor = state.units[0].position;
    for unit in &mut state.units {
        unit.position = anchor;
    }
    let result = step(&mut state, &[]).unwrap();
    result
        .events
        .iter()
        .find_map(|e| match e {
            BattleEvent::Attacked { attacker, .. } => Some(attacker.0),
            _ => None,
        })
        .expect("붙어 있으니 첫 틱에 공격이 있다")
}

#[test]
fn the_faster_unit_acts_first_wherever_it_sits_in_the_list() {
    for seed in 0..40 {
        for flip in [false, true] {
            assert_eq!(first_attacker(seed, RULE_VERSION, &[(2, 125)], flip), 2);
            assert_eq!(first_attacker(seed, RULE_VERSION, &[(1, 125)], flip), 1);
        }
    }
}

#[test]
fn equal_agility_ties_are_broken_by_the_seed_not_by_list_position() {
    let firsts: Vec<u64> = (0..200)
        .map(|seed| first_attacker(seed, RULE_VERSION, &[], false))
        .collect();
    let ones = firsts.iter().filter(|id| **id == 1).count();
    assert!((60..=140).contains(&ones), "1번이 먼저 친 판 {ones}/200");
    // 같은 시드는 목록 순서를 뒤집어도 같은 유닛이 먼저 친다 (결정적, 순서 무관).
    for seed in 0..50 {
        assert_eq!(
            first_attacker(seed, RULE_VERSION, &[], false),
            first_attacker(seed, RULE_VERSION, &[], true),
            "시드 {seed}"
        );
    }
}

#[test]
fn version_25_keeps_the_list_order() {
    for seed in 0..40 {
        assert_eq!(first_attacker(seed, 25, &[(2, 125)], false), 1);
        assert_eq!(first_attacker(seed, 25, &[(2, 125)], true), 2);
    }
}
