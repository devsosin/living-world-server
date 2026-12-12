use living_world_domain::EntityId;
use living_world_domain::unit::Tactic;

use super::fixtures::*;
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

fn wolf_x_after_first_tick(tactic: Tactic, hp: u32) -> (f64, f64) {
    let mut setup = squad(tactic);
    setup.participants[1].hp = hp;
    let mut state = start_battle(setup).unwrap();
    let before = state.units[1].position;
    step(&mut state, &[]).unwrap();
    (before.x, state.units[1].position.x)
}

#[test]
fn retreat_threshold_differs_by_preset() {
    // HP 40%: 후퇴 프리셋은 가장자리(왼쪽)로, 균형·공격은 적 쪽(오른쪽)으로
    let (before, after) = wolf_x_after_first_tick(Tactic::Retreat, 40);
    assert!(after < before);
    for tactic in [Tactic::Balanced, Tactic::Attack] {
        let (before, after) = wolf_x_after_first_tick(tactic, 40);
        assert!(after > before);
    }
    // HP 10%: 균형도 물러나고 공격만 계속 싸운다
    let (before, after) = wolf_x_after_first_tick(Tactic::Balanced, 10);
    assert!(after < before);
    let (before, after) = wolf_x_after_first_tick(Tactic::Attack, 10);
    assert!(after > before);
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
        config.nearest_edge_point(Vec2::new(3.0, 8.0)),
        Vec2::new(0.0, 8.0)
    );
    assert_eq!(
        config.nearest_edge_point(Vec2::new(20.0, 8.0)),
        Vec2::new(24.0, 8.0)
    );
    assert_eq!(
        config.nearest_edge_point(Vec2::new(12.0, 2.0)),
        Vec2::new(12.0, 0.0)
    );
}
