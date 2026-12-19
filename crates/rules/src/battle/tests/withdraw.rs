use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::outcome::judge;
use crate::battle::*;

const WOUNDED: u32 = 10;

/// 플레이어(1)와 먼 적(2), 그리고 HP 가 낮아 후퇴하는 아군 늑대(3).
fn retreating_wolf() -> BattleState {
    let sturdy = stats(10_000, 1, 0);
    let mut p = vec![
        participant(1, Side::Allied, true, sturdy),
        participant(2, Side::Hostile, false, sturdy),
        participant(3, Side::Allied, false, stats(100, 5, 0)),
    ];
    p[2].hp = WOUNDED;
    start_fleeing(BattleSetup::new(BattleId(1), 7, p), 3)
}

fn withdrawn_tick(state: &BattleState, id: u64) -> Option<Tick> {
    state
        .units
        .iter()
        .find(|u| u.id == EntityId(id))?
        .withdrawn_at
}

fn record(ticks: &[TickResult], id: u64) -> UnitRecord {
    let last = ticks.last().unwrap();
    last.records
        .iter()
        .find(|r| r.id == EntityId(id))
        .unwrap()
        .clone()
}

#[test]
fn retreating_unit_leaves_the_battle_when_it_reaches_the_zone() {
    let (state, ticks) = run_state(retreating_wolf());
    let tick = withdrawn_tick(&state, 3).expect("withdrew");
    let wolf = state.units.iter().find(|u| u.id == EntityId(3)).unwrap();
    assert_eq!(wolf.hp, WOUNDED);
    assert!(state.config.in_flee_zone(wolf.position));
    let withdrew: Vec<Tick> = ticks
        .iter()
        .filter(|t| {
            t.events
                .contains(&BattleEvent::Withdrew { unit: EntityId(3) })
        })
        .map(|t| t.tick)
        .collect();
    assert_eq!(withdrew, vec![tick]);
    assert!(ticks[tick as usize - 1].units[2].withdrawn);
}

#[test]
fn a_withdrawn_unit_no_longer_moves_attacks_or_gets_targeted() {
    let mut state = retreating_wolf();
    state.units[1].stats = stats(10_000, 50, 100);
    let (state, ticks) = run_state(state);
    let tick = withdrawn_tick(&state, 3).unwrap();
    let after = &ticks[tick as usize..];
    assert!(!after.is_empty());
    let parked = ticks[tick as usize - 1].units[2].position;
    for t in after {
        assert_eq!(t.units[2].position, parked);
        assert_eq!(t.units[2].hp, WOUNDED);
        for e in &t.events {
            if let BattleEvent::Attacked {
                attacker, target, ..
            } = e
            {
                assert_ne!(*attacker, EntityId(3));
                assert_ne!(*target, EntityId(3));
            }
        }
    }
}

#[test]
fn unit_records_match_the_events() {
    let mut state = retreating_wolf();
    state.units[0].stats = stats(10_000, 30, 100);
    state.units[1].stats = stats(10_000, 20, 100);
    let (_, ticks) = run_state(state);
    let sum = |by: Option<u64>, to: Option<u64>| -> u32 {
        ticks
            .iter()
            .flat_map(|t| &t.events)
            .filter_map(|e| match e {
                BattleEvent::Attacked {
                    attacker,
                    target,
                    damage,
                    ..
                } if by.is_none_or(|b| attacker.0 == b) && to.is_none_or(|x| target.0 == x) => {
                    Some(*damage)
                }
                _ => None,
            })
            .sum()
    };
    for id in [1, 2, 3] {
        let r = record(&ticks, id);
        assert_eq!(r.damage_dealt, sum(Some(id), None), "dealt {id}");
        assert_eq!(r.damage_taken, sum(None, Some(id)), "taken {id}");
    }
    assert!(record(&ticks, 1).damage_dealt > 0);
}

#[test]
fn records_are_empty_until_the_battle_ends() {
    let (_, ticks) = run_state(retreating_wolf());
    let (last, rest) = ticks.split_last().unwrap();
    assert!(rest.iter().all(|t| t.records.is_empty()));
    assert_eq!(last.records.len(), 3);
}

#[test]
fn defeat_records_agree_with_injured_units() {
    let mut p = duel(stats(5, 1, 0), stats(500, 100, 100));
    p.push(participant(3, Side::Allied, false, stats(500, 1, 0)));
    let mut wolf = participant(4, Side::Allied, false, stats(100, 1, 0));
    wolf.hp = WOUNDED;
    p.push(wolf);
    let (state, ticks) = run_state(start_fleeing(BattleSetup::new(BattleId(1), 1, p), 4));
    let Some(BattleOutcome::Defeat(penalty)) = &state.outcome else {
        panic!("defeat expected: {:?}", state.outcome);
    };
    assert_eq!(penalty.injured_units, vec![EntityId(3)]);
    let last = ticks.last().unwrap();
    let injured: Vec<EntityId> = last
        .records
        .iter()
        .filter(|r| r.injured)
        .map(|r| r.id)
        .collect();
    assert_eq!(injured, penalty.injured_units);
    let wolf = record(&ticks, 4);
    assert!(wolf.withdrawn && !wolf.injured && wolf.withdrawn_tick.is_some());
}

#[test]
fn tick_cap_hp_sum_ignores_withdrawn_units() {
    let s = stats(100, 1, 0);
    let mut p = duel(s, s);
    p.push(participant(3, Side::Allied, false, s));
    let mut state = start_battle(BattleSetup::new(BattleId(1), 1, p)).unwrap();
    state.tick = state.config.max_ticks;
    state.units[0].hp = 30;
    state.units[1].hp = 50;
    assert!(matches!(judge(&state), Some(BattleOutcome::Victory(_))));
    // 이탈 유닛이 빠지면 0.3 대 0.5 로 아군이 진다.
    state.units[2].withdrawn_at = Some(3);
    assert!(matches!(judge(&state), Some(BattleOutcome::Defeat(_))));
}

#[test]
fn a_fled_enemy_that_took_no_damage_gives_no_bounty_but_a_defeated_one_does() {
    let mut p = duel(stats(1_000, 100, 100), stats(1, 1, 0));
    p[1].bounty = Bounty {
        experience: 7,
        gold: 1,
        boss: false,
        drops: vec![],
        member_drops: vec![],
    };
    let mut runner = participant(3, Side::Hostile, false, stats(100, 1, 0));
    runner.hp = WOUNDED;
    runner.bounty = Bounty {
        experience: 50,
        gold: 50,
        boss: false,
        drops: vec![],
        member_drops: vec![],
    };
    p.push(runner);
    let (state, ticks) = run_state(start_fleeing(BattleSetup::new(BattleId(1), 1, p), 3));
    let Some(BattleOutcome::Victory(reward)) = &state.outcome else {
        panic!("victory expected: {:?}", state.outcome);
    };
    assert_eq!((reward.experience, reward.gold), (7, 1));
    assert!(record(&ticks, 3).withdrawn);
}

#[test]
fn an_enemy_side_that_fully_withdraws_without_damage_ends_the_battle_without_reward() {
    let mut p = duel(stats(1_000, 1, 0), stats(100, 1, 0));
    p[1].hp = WOUNDED;
    p[1].bounty = Bounty {
        experience: 50,
        gold: 50,
        boss: false,
        drops: vec![],
        member_drops: vec![],
    };
    let (state, ticks) = run_state(start_fleeing(BattleSetup::new(BattleId(1), 1, p), 2));
    assert_eq!(
        state.outcome,
        Some(BattleOutcome::Victory(BattleReward::default()))
    );
    assert_eq!(record(&ticks, 2).withdrawn_tick, withdrawn_tick(&state, 2));
}

#[test]
fn a_withdrawn_taming_target_can_no_longer_be_tamed() {
    let mut p = duel(stats(10_000, 1, 0), stats(100, 1, 0));
    p[1].tame = Some(tameable());
    p[1].hp = WOUNDED;
    p.push(participant(3, Side::Hostile, false, stats(10_000, 1, 0)));
    let mut state = start_battle(BattleSetup::new(BattleId(1), 1, p)).unwrap();
    let tame = BattleCommand::Tame {
        target: EntityId(2),
    };
    while withdrawn_tick(&state, 2).is_none() {
        step(&mut state, &[]).unwrap();
    }
    state.units[0].position = Vec2::new(state.units[1].position.x - 1.0, state.units[1].position.y);
    assert_eq!(
        validate_command(&state, EntityId(1), &tame),
        Err(CommandError::InvalidTarget)
    );
}

#[test]
fn the_same_input_gives_the_same_records() {
    let a = run_state(retreating_wolf()).1;
    let b = run_state(retreating_wolf()).1;
    assert_eq!(a.last().unwrap().records, b.last().unwrap().records);
}
