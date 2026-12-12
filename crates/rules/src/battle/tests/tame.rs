//! 테이밍 판정: 시드 재현, 성공 시 전투에서 제거·기록, 중복 방지, 종료 판정.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;
use crate::capture::{TameLedger, TameProfile, capture_chance};
use crate::random::SeededRandom;

const PLAYER: EntityId = EntityId(1);
const FOE: EntityId = EntityId(2);
const OTHER: EntityId = EntityId(3);
const TAME: BattleCommand = BattleCommand::Tame { target: FOE };

/// 플레이어(1), 포획 가능 적(2, 가까이), 포획 불가 둘째 적(3). 첫 난수가 `success` 가 되는 시드.
fn battle(success: bool) -> BattleState {
    let strong = stats(500, 10, 20);
    let mut players = duel(strong, strong);
    players[0].taming_skill = 2;
    players[1].tame = Some(TameProfile {
        species: None,
        base_rate: 0.3,
        resistance: 0.0,
    });
    players.push(participant(3, Side::Hostile, false, strong));
    let chance = capture_chance(players[1].tame.as_ref().unwrap(), 1.0, 2);
    let seed = seed_for(chance, success);
    let mut state = start_battle(BattleSetup::new(BattleId(1), seed, players)).unwrap();
    let player = state.units[0].position;
    state.units[1].position = Vec2::new(player.x + 1.5, player.y);
    state
}

#[test]
fn success_removes_the_monster_and_records_it_with_its_hp_and_tick() {
    let mut state = battle(true);
    state.units[1].hp = 123;
    let result = step(&mut state, &[(1, TAME)]).unwrap();
    assert!(result.events.contains(&BattleEvent::TameAttempted {
        unit: PLAYER,
        target: FOE,
        success: true,
    }));
    assert!(state.units.iter().all(|u| u.id != FOE));
    assert!(result.units.iter().all(|u| u.id != FOE));
    let [monster] = state.tamed() else {
        panic!("one tamed monster")
    };
    assert_eq!((monster.id, monster.hp, monster.tick), (FOE, 123, 1));
    // 다른 적이 남아 있어 전투는 계속된다.
    assert!(result.outcome.is_none());
}

#[test]
fn taming_the_last_foe_ends_the_battle_without_its_bounty() {
    let mut state = battle(true);
    state.units.retain(|u| u.id != OTHER);
    state.units[1].bounty.gold = 50;
    let result = step(&mut state, &[(1, TAME)]).unwrap();
    assert_eq!(
        result.outcome,
        Some(BattleOutcome::Victory(BattleReward::default()))
    );
    assert_eq!(state.tamed().len(), 1);
}

#[test]
fn failure_keeps_the_monster_and_the_battle() {
    let mut state = battle(false);
    state.units.retain(|u| u.id != OTHER);
    let result = step(&mut state, &[(1, TAME)]).unwrap();
    assert!(result.events.contains(&BattleEvent::TameAttempted {
        unit: PLAYER,
        target: FOE,
        success: false,
    }));
    assert!(state.units.iter().any(|u| u.id == FOE));
    assert!(state.tamed().is_empty() && result.outcome.is_none());
}

#[test]
fn the_same_seed_and_log_give_the_same_result() {
    for success in [true, false] {
        let run_once = || {
            let mut state = battle(success);
            let result = step(&mut state, &[(1, TAME)]).unwrap();
            (result.events, state.tamed().len())
        };
        assert_eq!(run_once(), run_once());
        assert_eq!(run_once().1, usize::from(success));
    }
}

#[test]
fn a_tamed_monster_cannot_be_tamed_again_in_the_same_battle() {
    let mut state = battle(true);
    step(&mut state, &[(1, TAME)]).unwrap();
    let again = step(&mut state, &[(2, TAME)]).unwrap();
    assert_eq!(again.rejected, vec![(TAME, CommandError::InvalidTarget)]);
    assert_eq!(state.tamed().len(), 1);
    let mut ledger = TameLedger::default();
    assert!(ledger.claim(&state.tamed()[0]));
    assert!(!ledger.claim(&state.tamed()[0]));
}

#[test]
fn an_unreachable_or_untameable_second_foe_is_not_affected() {
    let mut state = battle(true);
    let other = BattleCommand::Tame { target: OTHER };
    let result = step(&mut state, &[(1, other)]).unwrap();
    assert_eq!(result.rejected, vec![(other, CommandError::NotTameable)]);
    assert!(state.tamed().is_empty());
}

#[test]
fn a_lower_hp_target_is_tamed_by_more_seeds() {
    let wins = |hp: u32| {
        (0..400)
            .filter(|&seed| {
                let mut state = battle(true);
                state.rng = SeededRandom::new(seed);
                state.units[1].hp = hp;
                step(&mut state, &[(1, TAME)]).unwrap();
                !state.tamed().is_empty()
            })
            .count()
    };
    assert!(wins(50) > wins(500));
}
