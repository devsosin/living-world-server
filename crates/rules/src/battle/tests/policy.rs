use living_world_domain::EntityId;
use living_world_domain::unit::Tactic;

use super::fixtures::*;
use crate::battle::constants::RULE_VERSION;
use crate::battle::*;

/// 아군 `[플레이어 1, 늑대 3]` 대 적 `[2, 4]`: 늑대(아래쪽)에게는 4 가 가깝고, 플레이어(위쪽)에게는 2 가 가깝다.
fn squad(wolf: Tactic) -> BattleSetup {
    let s = stats(100, 5, 10);
    let mut p = vec![
        participant(1, Side::Allied, true, s),
        participant(3, Side::Allied, false, s),
        participant(2, Side::Hostile, false, s),
        participant(4, Side::Hostile, false, s),
    ];
    p[1].tactic = wolf;
    BattleSetup::new(BattleId(1), 7, p)
}

fn first_target_of(setup: BattleSetup, attacker: u64) -> Option<EntityId> {
    let (_, ticks) = run(setup);
    ticks.iter().flat_map(|t| &t.events).find_map(|e| match e {
        BattleEvent::Attacked {
            attacker: a,
            target,
            ..
        } if a.0 == attacker => Some(*target),
        _ => None,
    })
}

#[test]
fn presets_are_ordered_data() {
    let [a, b, r] = [Tactic::Attack, Tactic::Balanced, Tactic::Retreat].map(AutoPolicy::preset);
    assert!(a.retreat_below < b.retreat_below && b.retreat_below < r.retreat_below);
    assert_eq!(a.target, TargetRule::LowestHp);
    assert_eq!(b.target, TargetRule::Nearest);
    assert!(a.engage_distance.is_none() && r.engage_distance.is_some());
    assert_eq!(AutoPolicy::preset(Tactic::default()), b);
}

#[test]
fn combatants_start_with_their_preset_policy() {
    let mut setup = squad(Tactic::Retreat);
    setup.participants[0].tactic = Tactic::Attack;
    let state = start_battle(setup).unwrap();
    assert_eq!(state.units[0].policy, AutoPolicy::preset(Tactic::Attack));
    assert_eq!(state.units[1].policy, AutoPolicy::preset(Tactic::Retreat));
}

#[test]
fn attack_preset_targets_the_weakest_but_balanced_the_nearest() {
    let mut balanced = squad(Tactic::Balanced);
    balanced.participants[2].hp = 50; // 적 2 는 약하지만 늑대에게 멀다 (후퇴 임계 0.2 위)
    let mut attack = squad(Tactic::Attack);
    attack.participants[2].hp = 50;
    assert_eq!(first_target_of(balanced, 3), Some(EntityId(4)));
    assert_eq!(first_target_of(attack, 3), Some(EntityId(2)));
}

#[test]
fn balanced_squad_guards_a_hurt_player_but_attack_does_not() {
    let mut balanced = squad(Tactic::Balanced);
    balanced.participants[0].hp = 30; // 비율 0.3 < 0.5, 위협은 플레이어에게 가까운 2
    let mut attack = squad(Tactic::Attack);
    attack.participants[0].hp = 30;
    attack.participants[3].hp = 50; // 약한 적 4 는 늑대 쪽
    assert_eq!(first_target_of(balanced, 3), Some(EntityId(2)));
    assert_eq!(first_target_of(attack, 3), Some(EntityId(4)));
}

fn wolf_flee_chance(tactic: Tactic, hp: u32) -> f64 {
    let mut setup = squad(tactic);
    setup.participants[1].hp = hp;
    start_battle(setup).unwrap().units[1].flee_chance(RULE_VERSION)
}

#[test]
fn flee_chance_starts_below_the_preset_threshold() {
    // HP 40%: 후퇴 프리셋만 도주 확률이 생긴다
    assert!(wolf_flee_chance(Tactic::Retreat, 40) > 0.0);
    assert_eq!(wolf_flee_chance(Tactic::Balanced, 40), 0.0);
    assert_eq!(wolf_flee_chance(Tactic::Attack, 40), 0.0);
    // HP 10%: 균형도 도주 확률이 생기고 공격은 끝까지 싸운다
    assert!(wolf_flee_chance(Tactic::Balanced, 10) > 0.0);
    assert_eq!(wolf_flee_chance(Tactic::Attack, 10), 0.0);
}

#[test]
fn retreat_preset_holds_position_until_the_enemy_is_close() {
    let mut state = start_battle(squad(Tactic::Retreat)).unwrap();
    let start = state.units[1].position;
    step(&mut state, &[]).unwrap();
    assert_eq!(state.units[1].position, start);
}

#[test]
fn solo_player_battle_is_deterministic_and_ends_within_the_cap() {
    let make = || BattleSetup::new(BattleId(1), 42, duel(stats(100, 8, 10), stats(100, 8, 10)));
    let (a, ticks_a) = run(make());
    let (b, ticks_b) = run(make());
    assert_eq!(a.outcome, b.outcome);
    assert_eq!(ticks_a, ticks_b);
    assert!(a.tick <= a.config.max_ticks);
}

#[test]
fn automatic_units_only_use_normal_attacks() {
    let (_, ticks) = run(squad(Tactic::Attack));
    let skills = ticks
        .iter()
        .flat_map(|t| &t.events)
        .filter(|e| matches!(e, BattleEvent::SkillUsed { .. }))
        .count();
    assert_eq!(skills, 0);
    assert!(first_target_of(squad(Tactic::Balanced), 3).is_some());
}

#[test]
fn nearest_edge_point_picks_the_closest_border() {
    let config = BattleConfig::default();
    assert_eq!(
        config.nearest_edge_point(Vec2::new(3.0, 16.0)),
        Vec2::new(0.0, 16.0)
    );
    assert_eq!(
        config.nearest_edge_point(Vec2::new(44.0, 16.0)),
        Vec2::new(48.0, 16.0)
    );
    assert_eq!(
        config.nearest_edge_point(Vec2::new(12.0, 2.0)),
        Vec2::new(12.0, 0.0)
    );
}
