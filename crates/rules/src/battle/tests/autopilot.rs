//! 자동 조종 (D-017): 켜면 스킬·테이밍을 정책대로 쓰고, 끄면(기본) 일반 공격만 한다.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;

const FOE: EntityId = EntityId(2);
const ON: BattleCommand = BattleCommand::Autopilot { on: true };

fn battle(players: Vec<BattleParticipant>) -> BattleState {
    start_battle(BattleSetup::new(BattleId(1), 7, players)).unwrap()
}

fn skills_used(ticks: &[TickResult]) -> Vec<Ability> {
    ticks
        .iter()
        .flat_map(|t| &t.events)
        .filter_map(|e| match e {
            BattleEvent::SkillUsed { skill, .. } => Some(*skill),
            _ => None,
        })
        .collect()
}

#[test]
fn without_autopilot_the_player_only_attacks() {
    let strong = stats(300, 10, 20);
    let (_, ticks) = run(BattleSetup::new(BattleId(1), 7, duel(strong, strong)));
    assert!(skills_used(&ticks).is_empty());
}

#[test]
fn autopilot_casts_fireball_when_a_foe_is_in_range() {
    let strong = stats(300, 10, 20);
    let mut state = battle(duel(strong, strong));
    state.units[1].position = Vec2::new(state.units[0].position.x + 5.0, state.units[0].position.y);
    let first = step(&mut state, &[(1, ON)]).unwrap();
    assert!(state.units[0].autopilot);
    assert_eq!(skills_used(&[first]), vec![Ability::Fireball]);
    assert_eq!(state.command_log(), &[LoggedCommand::solo(1, ON)]);
}

#[test]
fn autopilot_guards_when_hurt_and_a_foe_is_adjacent() {
    let strong = stats(300, 10, 20);
    let mut state = battle(duel(strong, strong));
    state.units[0].hp = 100;
    state.units[0].mp = 0;
    state.units[1].position = Vec2::new(state.units[0].position.x + 1.0, state.units[0].position.y);
    let first = step(&mut state, &[(1, ON)]).unwrap();
    assert_eq!(skills_used(&[first]), vec![Ability::Guard]);
    assert!(state.units[0].guard_ticks > 0);
}

#[test]
fn autopilot_tames_a_weakened_tameable_foe() {
    let strong = stats(300, 10, 20);
    let mut players = duel(strong, strong);
    players[1].tame = Some(tameable());
    let mut state = battle(players);
    state.units[1].hp = 100;
    state.units[1].position = Vec2::new(state.units[0].position.x + 2.0, state.units[0].position.y);
    let first = step(&mut state, &[(1, ON)]).unwrap();
    assert!(first.events.iter().any(|e| matches!(
        e,
        BattleEvent::TameAttempted { target, .. } if *target == FOE
    )));
}

#[test]
fn autopilot_battles_replay_to_the_same_result() {
    let strong = stats(300, 10, 20);
    let log = [(1, ON)];
    let setup = || BattleSetup::new(BattleId(1), 11, duel(strong, strong));
    let (a, _) = replay(setup(), &log).unwrap();
    let (b, _) = replay(setup(), &log).unwrap();
    assert_eq!(a.outcome, b.outcome);
    assert_eq!(a.tick, b.tick);
    assert!(a.units[0].autopilot);
}
