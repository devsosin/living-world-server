//! 아군 부대 유닛의 스킬 사용 순서 (D-159 A, 규칙 23).

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::constants::{ALLY_SKILL_RULE_VERSION, RULE_VERSION};
use crate::battle::*;

const UNIT: EntityId = EntityId(3);

/// 플레이어·아군 유닛(`UNIT`, MP `mp`)·적 하나. 유닛의 스킬 순서는 `order`.
fn setup_with(order: &[Ability], mp: u32, version: u32) -> BattleSetup {
    let mut p = duel(stats(10_000, 1, 0), stats(400, 1, 0));
    p.push(participant(3, Side::Allied, false, stats(100, 12, 10)));
    p[2].mp = mp;
    p[2].stats.max_mp = mp;
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.config.rule_version = version;
    setup.unit_skill_orders = vec![(UNIT, order.to_vec())];
    setup
}

fn skills_used(ticks: &[TickResult]) -> Vec<Ability> {
    ticks
        .iter()
        .flat_map(|tick| &tick.events)
        .filter_map(|event| match event {
            BattleEvent::SkillUsed { unit, skill, .. } if *unit == UNIT => Some(*skill),
            _ => None,
        })
        .collect()
}

#[test]
fn a_unit_uses_the_first_usable_skill_and_pays_mp_and_counts_the_use() {
    let (state, ticks) = run(setup_with(&[Ability::Fireball], 36, RULE_VERSION));
    let used = skills_used(&ticks);
    assert!(!used.is_empty() && used.iter().all(|s| *s == Ability::Fireball));
    let unit = &state.units[2];
    assert_eq!(unit.counters.used(Ability::Fireball) as usize, used.len());
    assert!(used.len() <= 3, "MP 36 / 12 = 최대 3번: {}", used.len());
    assert_eq!(unit.mp, 36 - 12 * u32::try_from(used.len()).unwrap());
    assert!(unit.counters.attack_hits > 0, "MP 가 떨어지면 일반 공격");
}

#[test]
fn a_unit_without_enough_mp_falls_back_to_the_normal_attack() {
    let (state, ticks) = run(setup_with(&[Ability::Fireball], 11, RULE_VERSION));
    assert!(skills_used(&ticks).is_empty());
    assert!(state.units[2].counters.attack_hits > 0);
    assert_eq!(state.units[2].mp, 11);
}

#[test]
fn the_order_decides_which_skill_goes_first() {
    let first = |order: &[Ability]| {
        skills_used(&run(setup_with(order, 100, RULE_VERSION)).1)
            .first()
            .copied()
    };
    // 둘 다 쓸 수 있는 거리에서는 목록 앞쪽이 먼저다. 화염구는 먼 거리부터, 강타는 근접부터라 처음 쓸 수 있는 쪽이 달라진다.
    assert_eq!(
        first(&[Ability::Fireball, Ability::PowerStrike]),
        Some(Ability::Fireball)
    );
    assert_eq!(
        first(&[Ability::PowerStrike, Ability::Fireball]),
        Some(Ability::Fireball),
        "근접 전에는 강타를 못 쓰니 다음 스킬로 넘어간다"
    );
    assert!(first(&[]).is_none());
}

#[test]
fn old_versions_ignore_the_skill_order() {
    let setup = setup_with(&[Ability::Fireball], 36, ALLY_SKILL_RULE_VERSION - 1);
    let state = start_battle(setup.clone()).unwrap();
    assert!(state.units[2].skill_order.is_empty());
    assert!(skills_used(&run(setup).1).is_empty());
}

#[test]
fn hostile_units_and_the_player_ignore_the_order() {
    let mut setup = setup_with(&[Ability::Fireball], 36, RULE_VERSION);
    setup.unit_skill_orders = vec![
        (EntityId(1), vec![Ability::Fireball]),
        (EntityId(2), vec![Ability::Fireball]),
    ];
    let (_, ticks) = run(setup);
    assert!(skills_used(&ticks).is_empty());
}
