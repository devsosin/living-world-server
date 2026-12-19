use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::ItemId;

use super::fixtures::*;
use crate::battle::*;

#[test]
fn same_seed_and_log_give_same_ticks() {
    let mk = |seed| {
        let mut p = duel(stats(60, 9, 20), stats(60, 9, 20));
        p.push(participant(3, Side::Allied, false, stats(40, 7, 10)));
        BattleSetup::new(BattleId(1), seed, p)
    };
    let (_, a) = run(mk(7));
    let (_, b) = run(mk(7));
    assert_eq!(a, b);
    let (_, c) = run(mk(8));
    assert_ne!(a, c);
}

#[test]
fn log_records_commands_for_their_tick_and_replays() {
    let setup = BattleSetup::new(BattleId(1), 3, duel(stats(60, 9, 20), stats(60, 9, 20)));
    let log = [
        (2, BattleCommand::ResumeAuto),
        (99, BattleCommand::ResumeAuto),
    ];
    let mut state = start_battle(setup.clone()).unwrap();
    while !state.is_finished() {
        step(&mut state, &log).unwrap();
    }
    assert_eq!(
        state.command_log(),
        &[LoggedCommand::solo(2, BattleCommand::ResumeAuto)]
    );
    assert_eq!(state.seed(), 3);
    assert_eq!(state.rule_version(), constants::RULE_VERSION);
    let (again, _) = replay(setup, &log).unwrap();
    assert_eq!(again.units, state.units);
}

#[test]
fn hit_chance_is_clamped_to_5_and_95_percent() {
    let hi = stats(10, 1, 10_000);
    let lo = stats(10, 1, 0);
    let dodger = Attributes {
        evasion: 10_000,
        ..lo
    };
    assert_eq!(hit_chance(0.75, &hi, &lo), 0.95);
    assert_eq!(hit_chance(0.75, &lo, &dodger), 0.05);
    assert!((hit_chance(0.75, &stats(10, 1, 10), &lo) - 0.85).abs() < 1e-12);
}

#[test]
fn damage_has_a_floor() {
    assert_eq!(damage(&stats(10, 9, 0), &stats(10, 1, 0)), 7);
    assert_eq!(
        damage(&stats(10, 1, 0), &stats(10, 1, 0)),
        constants::MIN_DAMAGE
    );
}

#[test]
fn battle_without_input_ends_within_the_tick_cap() {
    let weak = stats(10_000, 1, 0);
    let (state, ticks) = run(BattleSetup::new(BattleId(1), 1, duel(weak, weak)));
    assert!(state.tick <= constants::MAX_TICKS);
    assert_eq!(ticks.len() as u32, state.tick);
    assert!(state.is_finished());
}

#[test]
fn a_boss_bounty_is_counted_apart_inside_the_total_experience() {
    let mut p = duel(stats(200, 100, 100), stats(5, 1, 0));
    p[1].bounty = Bounty {
        experience: 30,
        gold: 0,
        boss: true,
        drops: vec![],
        member_drops: vec![],
    };
    let mut minion = participant(3, Side::Hostile, false, stats(5, 1, 0));
    minion.bounty = Bounty {
        experience: 8,
        gold: 0,
        boss: false,
        drops: vec![],
        member_drops: vec![],
    };
    p.push(minion);
    let (state, _) = run(BattleSetup::new(BattleId(1), 1, p));
    let Some(BattleOutcome::Victory(reward)) = state.outcome else {
        panic!("승리여야 한다: {:?}", state.outcome);
    };
    assert_eq!((reward.experience, reward.boss_experience), (38, 30));
}

#[test]
fn victory_pays_summed_bounty() {
    let mut p = duel(stats(200, 100, 100), stats(5, 1, 0));
    p[1].bounty = Bounty {
        experience: 30,
        gold: 12,
        boss: false,
        drops: vec![ItemId::new("fang")],
        member_drops: vec![],
    };
    let (state, ticks) = run(BattleSetup::new(BattleId(1), 1, p));
    let reward = BattleReward {
        experience: 30,
        boss_experience: 0,
        gold: 12,
        drops: vec![ItemId::new("fang")],
    };
    assert_eq!(state.outcome, Some(BattleOutcome::Victory(reward)));
    let last = ticks.last().unwrap();
    assert!(
        last.events
            .iter()
            .any(|e| matches!(e, BattleEvent::Defeated { unit } if *unit == EntityId(2)))
    );
    assert_eq!(last.outcome, state.outcome);
}

#[test]
fn defeat_injures_squad_but_not_player() {
    let mut p = duel(stats(5, 1, 0), stats(500, 100, 100));
    p.push(participant(3, Side::Allied, false, stats(500, 1, 0)));
    let (state, _) = run(BattleSetup::new(BattleId(1), 1, p));
    let Some(BattleOutcome::Defeat(penalty)) = state.outcome else {
        panic!("{:?}", state.outcome)
    };
    assert_eq!(penalty.injured_units, vec![EntityId(3)]);
    assert_eq!(
        penalty.hp_recovery_ratio,
        constants::DEFEAT_HP_RECOVERY_RATIO
    );
}

#[test]
fn reaching_the_edge_zone_flees_at_once_without_reward() {
    let mut p = duel(stats(100, 1, 0), stats(100, 1, 0));
    p[1].bounty.gold = 50;
    let edge = Vec2::new(0.0, 8.0);
    let log = [(1, BattleCommand::MoveUnit { to: edge })];
    let (state, ticks) = replay(BattleSetup::new(BattleId(1), 1, p), &log).unwrap();
    assert_eq!(state.outcome, Some(BattleOutcome::Fled));
    assert!(state.tick < 20);
    let pos = ticks.last().unwrap().units[0].position;
    assert!(state.config.in_flee_zone(pos));
    let mut ledger = RewardLedger::default();
    assert_eq!(ledger.claim(BattleId(1), &BattleOutcome::Fled), None);
}

fn capped(player_hp: u32, enemy_hp: u32) -> BattleOutcome {
    let mut p = duel(stats(100, 1, 0), stats(100, 1, 0));
    (p[0].hp, p[1].hp) = (player_hp, enemy_hp);
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.config.max_ticks = 1;
    run(setup).0.outcome.unwrap()
}

#[test]
fn tick_cap_compares_hp_ratio_sums() {
    assert!(matches!(capped(80, 50), BattleOutcome::Victory(_)));
    assert!(matches!(capped(50, 80), BattleOutcome::Defeat(_)));
    assert_eq!(capped(70, 70), BattleOutcome::Draw);
}

#[test]
fn tick_cap_victory_pays_only_defeated_enemies() {
    let mut p = duel(stats(100, 1, 0), stats(100, 1, 0));
    p[0].hp = 100;
    p[1].hp = 10;
    p[1].bounty.gold = 50;
    let mut dead = participant(3, Side::Hostile, false, stats(100, 1, 0));
    dead.hp = 0;
    dead.bounty.gold = 7;
    p.push(dead);
    let mut setup = BattleSetup::new(BattleId(1), 1, p);
    setup.config.max_ticks = 1;
    let Some(BattleOutcome::Victory(reward)) = run(setup).0.outcome else {
        panic!("victory expected");
    };
    assert_eq!(reward.gold, 7);
}

#[test]
fn finished_battle_rejects_step() {
    let (mut state, _) = run(BattleSetup::new(
        BattleId(1),
        1,
        duel(stats(200, 100, 100), stats(5, 1, 0)),
    ));
    assert_eq!(step(&mut state, &[]), Err(BattleError::AlreadyFinished));
}

#[test]
fn reward_is_paid_once_per_battle_id() {
    let outcome = BattleOutcome::Victory(BattleReward {
        experience: 5,
        boss_experience: 0,
        ..BattleReward::default()
    });
    let mut ledger = RewardLedger::default();
    assert!(ledger.claim(BattleId(1), &outcome).is_some());
    assert!(ledger.claim(BattleId(1), &outcome).is_none());
    assert!(ledger.claim(BattleId(2), &outcome).is_some());
    assert!(ledger.claim(BattleId(3), &BattleOutcome::Draw).is_none());
}

#[test]
fn setup_is_validated() {
    let s = stats(10, 1, 0);
    let start = |p| start_battle(BattleSetup::new(BattleId(1), 1, p)).err();
    assert_eq!(
        start(vec![participant(2, Side::Hostile, false, s)]),
        Some(BattleError::NoPlayerCharacter)
    );
    assert_eq!(
        start(vec![participant(1, Side::Allied, true, s)]),
        Some(BattleError::NoOpponent)
    );
    let mut hostile_player = duel(s, s);
    hostile_player[1].is_player_character = true;
    assert_eq!(start(hostile_player), Some(BattleError::PlayerNotAllied));
    let mut enemy_player = duel(s, s);
    (
        enemy_player[0].is_player_character,
        enemy_player[1].is_player_character,
    ) = (false, true);
    assert_eq!(start(enemy_player), Some(BattleError::PlayerNotAllied));
    let mut dup = duel(s, s);
    dup[1].id = EntityId(1);
    assert_eq!(start(dup), Some(BattleError::DuplicateUnit));
}

#[test]
fn units_start_inside_the_map_outside_the_flee_zone() {
    let mut p = duel(stats(10, 1, 0), stats(10, 1, 0));
    p.push(participant(3, Side::Allied, false, stats(10, 1, 0)));
    let state = start_battle(BattleSetup::new(BattleId(1), 1, p)).unwrap();
    assert!(
        state
            .units
            .iter()
            .all(|u| !state.config.in_flee_zone(u.position))
    );
}

#[test]
fn defeat_experience_never_drops_below_level_floor() {
    assert_eq!(experience_after_defeat(1000, 0, 0.1), 900);
    assert_eq!(experience_after_defeat(1000, 950, 0.1), 950);
    assert_eq!(experience_after_defeat(40, 100, 0.1), 40);
}
