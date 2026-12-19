use living_world_domain::EntityId;
use living_world_domain::ids::ItemId;

use super::fixtures::*;
use crate::battle::constants::{RULE_VERSION, TIMIDITY_RULE_VERSION};
use crate::battle::outcome::judge;
use crate::battle::record::record_damage;
use crate::battle::*;

const FOE: EntityId = EntityId(2);

/// 겁·태도 입력 전(19 이하)의 도주 식.
const OLD_FLEE_VERSION: u32 = TIMIDITY_RULE_VERSION - 1;

/// 적 하나가 HP `hp` 로 시작하는 결투 (플레이어는 거의 피해를 못 준다).
fn hurt_foe(seed: u64, hp: u32) -> BattleSetup {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p[1].hp = hp;
    BattleSetup::new(BattleId(1), seed, p)
}

fn flee_start_tick(seed: u64, hp: u32) -> Option<Tick> {
    let (state, _) = run(hurt_foe(seed, hp));
    state.units[1].withdrawn_at
}

fn mean_withdraw_tick(hp: u32) -> f64 {
    let ticks: Vec<f64> = (0..100)
        .map(|seed| f64::from(flee_start_tick(seed, hp).unwrap_or(constants::MAX_TICKS)))
        .collect();
    ticks.iter().sum::<f64>() / ticks.len() as f64
}

/// 플레이어 (6, 5) 와 도주 중인 적 (8, 5) 를 놓은 근접전. 적의 가장 가까운 가장자리는 위쪽이다.
fn chase() -> BattleState {
    let mut p = duel(stats(10_000, 10, 100), stats(10_000, 1, 0));
    p[1].bounty.experience = 40;
    p[1].bounty.gold = 20;
    let setup = BattleSetup::new(BattleId(1), 3, p);
    let mut state = start_fleeing(setup, 2);
    state.units[0].position = Vec2::new(6.0, 5.0);
    state.units[1].position = Vec2::new(8.0, 5.0);
    state
}

#[test]
fn flee_chance_is_zero_above_the_threshold_and_for_the_attack_preset() {
    let mut state = start_battle(hurt_foe(1, 100)).unwrap();
    assert_eq!(state.units[1].flee_chance(OLD_FLEE_VERSION), 0.0);
    state.units[1].hp = 20;
    assert_eq!(state.units[1].flee_chance(OLD_FLEE_VERSION), 0.0);
    state.units[1].policy.retreat_below = 0.0;
    state.units[1].hp = 1;
    assert_eq!(state.units[1].flee_chance(OLD_FLEE_VERSION), 0.0);
}

#[test]
fn lower_hp_or_morale_raises_the_flee_chance() {
    let mut state = start_battle(hurt_foe(1, 19)).unwrap();
    let at_19 = state.units[1].flee_chance(OLD_FLEE_VERSION);
    state.units[1].hp = 5;
    let at_5 = state.units[1].flee_chance(OLD_FLEE_VERSION);
    assert!(0.0 < at_19 && at_19 < at_5);
    state.units[1].morale = 0.3;
    assert!(state.units[1].flee_chance(OLD_FLEE_VERSION) > at_5);
    assert!(state.units[1].flee_chance(OLD_FLEE_VERSION) <= constants::FLEE_MAX_CHANCE_PER_TICK);
}

#[test]
fn lower_hp_flees_sooner_on_average() {
    assert!(mean_withdraw_tick(3) < mean_withdraw_tick(19));
}

#[test]
fn the_same_seed_gives_the_same_flight_but_seeds_differ() {
    assert_eq!(flee_start_tick(7, 12), flee_start_tick(7, 12));
    let mut distinct: Vec<_> = (0..40).map(|s| flee_start_tick(s, 12)).collect();
    distinct.sort();
    distinct.dedup();
    assert!(distinct.len() > 5, "flee timing should vary: {distinct:?}");
}

#[test]
fn damage_and_lost_allies_lower_morale_and_it_recovers_slowly() {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Hostile, false, stats(100, 1, 0)));
    let mut state = start_battle(BattleSetup::new(BattleId(1), 1, p)).unwrap();
    assert_eq!(state.units[1].morale, constants::MORALE_MAX);
    record_damage(&mut state, 0, 1, 50);
    assert!((state.units[1].morale - 0.5).abs() < 1e-9);
    record_damage(&mut state, 0, 2, 100);
    assert!(state.units[1].morale < 0.5 - constants::MORALE_LOSS_ALLY_LOST + 1e-9);
    let low = state.units[1].morale;
    step(&mut state, &[]).unwrap();
    assert!(state.units[1].morale > low && state.units[1].morale < low + 0.01);
}

#[test]
fn a_fleeing_unit_moves_slower_and_a_melee_unit_catches_it() {
    let mut state = chase();
    while !state.is_finished() && state.units[1].damage_taken == 0 && state.tick < 40 {
        step(&mut state, &[]).unwrap();
    }
    assert!(state.units[1].damage_taken > 0, "caught and hit");
    assert!(!state.units[1].is_withdrawn());
}

#[test]
fn a_fleeing_unit_does_not_attack_but_stays_a_target() {
    let mut state = chase();
    state.units[1].stats = stats(10_000, 50, 100);
    let result = step(&mut state, &[]).unwrap();
    assert!(result.units[1].fleeing);
    let foe_attacked = result
        .events
        .iter()
        .any(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if *attacker == FOE));
    assert!(!foe_attacked);
}

#[test]
fn a_fireball_finishes_a_fleeing_unit_for_the_full_reward() {
    let mut p = duel(stats(100, 15, 100), stats(100, 1, 0));
    p[1].hp = 10;
    p[1].bounty = Bounty {
        experience: 40,
        gold: 20,
        boss: false,
        drops: vec![],
        member_drops: vec![],
    };
    let mut state = start_fleeing(BattleSetup::new(BattleId(1), 1, p), 2);
    state.units[0].position = Vec2::new(3.0, 4.0);
    state.units[1].position = Vec2::new(8.0, 4.0);
    let cast = BattleCommand::UseSkill {
        skill: Ability::Fireball,
        target: Some(FOE),
    };
    step(&mut state, &[(1, cast)]).unwrap();
    let Some(BattleOutcome::Victory(reward)) = &state.outcome else {
        panic!("victory expected: {:?}", state.outcome);
    };
    assert_eq!((reward.experience, reward.gold), (40, 20));
}

#[test]
fn a_fled_enemy_pays_in_proportion_to_the_damage_dealt() {
    let mut p = duel(stats(1_000, 1, 0), stats(100, 1, 0));
    p[1].bounty = Bounty {
        experience: 50,
        gold: 11,
        boss: false,
        drops: vec![ItemId("wolf_pelt".into())],
        member_drops: vec![],
    };
    let mut state = start_fleeing(BattleSetup::new(BattleId(1), 1, p), 2);
    state.units[1].hp = 60;
    state.units[1].damage_taken = 40;
    let (state, _) = run_state(state);
    let Some(BattleOutcome::Victory(reward)) = &state.outcome else {
        panic!("victory expected: {:?}", state.outcome);
    };
    assert_eq!((reward.experience, reward.gold), (20, 4));
    assert!(reward.drops.is_empty(), "no drops without a defeat");
}

#[test]
fn a_fled_enemy_also_pays_when_the_tick_cap_decides() {
    let mut p = duel(stats(100, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Hostile, false, stats(100, 1, 0)));
    p[1].bounty.experience = 100;
    let mut state = start_battle(BattleSetup::new(BattleId(1), 1, p)).unwrap();
    state.tick = state.config.max_ticks;
    state.units[1].withdrawn_at = Some(5);
    state.units[1].damage_taken = 25;
    state.units[2].hp = 50;
    let Some(BattleOutcome::Victory(reward)) = judge(&state) else {
        panic!("victory expected");
    };
    assert_eq!(reward.experience, 25);
}

#[test]
fn the_frame_shows_fleeing_until_the_unit_withdraws() {
    let (_, ticks) = run_state(chase());
    assert!(ticks.first().unwrap().units[1].fleeing);
    let last = ticks.last().unwrap();
    assert!(last.units[1].withdrawn && !last.units[1].fleeing);
}

#[test]
fn a_withdrawal_shakes_the_morale_of_the_remaining_allies() {
    let mut p = duel(stats(100, 1, 0), stats(100, 1, 0));
    p.push(participant(3, Side::Hostile, false, stats(100, 1, 0)));
    let mut state = start_fleeing(BattleSetup::new(BattleId(1), 1, p), 2);
    state.units[1].position = Vec2::new(1.0, 4.0);
    step(&mut state, &[]).unwrap();
    assert!(state.units[1].is_withdrawn());
    assert!(state.units[2].morale < constants::MORALE_MAX);
}

fn timid_foe(timidity: u32, provoked: bool, hp: u32) -> BattleState {
    let mut setup = hurt_foe(1, hp);
    setup.unit_temper = vec![(FOE, Temper { timidity, provoked })];
    start_battle(setup).unwrap()
}

#[test]
fn v20_hostile_foes_start_fleeing_only_below_fifteen_percent() {
    assert_eq!(
        timid_foe(50, false, 15).units[1].flee_chance(RULE_VERSION),
        0.0
    );
    assert!(timid_foe(50, false, 14).units[1].flee_chance(RULE_VERSION) > 0.0);
}

#[test]
fn v20_provoked_foes_flee_from_thirty_five_percent_and_the_policy_is_ignored() {
    assert_eq!(
        timid_foe(50, true, 35).units[1].flee_chance(RULE_VERSION),
        0.0
    );
    assert!(timid_foe(50, true, 34).units[1].flee_chance(RULE_VERSION) > 0.0);
    let mut state = timid_foe(50, false, 10);
    state.units[1].policy.retreat_below = 0.0;
    assert!(state.units[1].flee_chance(RULE_VERSION) > 0.0);
}

#[test]
fn v20_chance_scales_with_timidity_and_is_capped_at_six_percent() {
    let at = |timidity| timid_foe(timidity, false, 1).units[1].flee_chance(RULE_VERSION);
    assert_eq!(at(0), 0.0);
    assert!(at(20) < at(40) && at(40) < at(50));
    assert!(at(100) <= constants::FLEE_MAX_CHANCE_PER_TICK_V20 + 1e-12);
    // 문서 예: 겁 40, HP 10%, 사기 0.7 → 약 1.5%.
    let mut state = timid_foe(40, false, 10);
    state.units[1].morale = 0.7;
    let chance = state.units[1].flee_chance(RULE_VERSION);
    assert!((chance - 0.0144).abs() < 0.001, "{chance}");
}

#[test]
fn allied_units_before_22_and_old_versions_keep_the_old_formula() {
    let state = timid_foe(0, false, 10);
    assert!(state.units[1].flee_chance(OLD_FLEE_VERSION) > 0.0);
    let mut ally = timid_foe(0, false, 10);
    ally.units[1].side = Side::Allied;
    assert!(ally.units[1].flee_chance(constants::ALLY_FLEE_RULE_VERSION - 1) > 0.0);
}

#[test]
fn a_version_19_battle_ignores_the_temper_input() {
    let mut setup = hurt_foe(1, 100);
    setup.config.rule_version = OLD_FLEE_VERSION;
    setup.unit_temper = vec![(
        FOE,
        Temper {
            timidity: 0,
            provoked: true,
        },
    )];
    let state = start_battle(setup).unwrap();
    assert_eq!(state.units[1].timidity, constants::TIMIDITY_BASE);
    assert!(!state.units[1].provoked);
}
