//! 고정 틱 진행.

use super::ai::{Action, decide};
use super::attack::{damage, hit_chance};
use super::errors::BattleError;
use super::events::{BattleEvent, TickResult, UnitFrame};
use super::outcome::judge;
use super::state::BattleState;
use super::types::{BattleCommand, Tick};
use crate::random::RandomSource;

/// 전투를 한 틱 진행한다. `commands` 중 이번 틱에 붙은 것만 적용·기록한다.
/// 유닛은 목록 순서대로 행동하고, 난수는 공격마다 한 번 뽑는다.
pub fn step(
    state: &mut BattleState,
    commands: &[(Tick, BattleCommand)],
) -> Result<TickResult, BattleError> {
    if state.is_finished() {
        return Err(BattleError::AlreadyFinished);
    }
    state.tick += 1;
    let tick = state.tick;
    state
        .command_log
        .extend(commands.iter().filter(|(t, _)| *t == tick).copied());

    let mut events = Vec::new();
    for index in 0..state.units.len() {
        act(state, index, &mut events);
    }
    state.outcome = judge(state);
    Ok(TickResult {
        tick,
        events,
        units: frame(state),
        outcome: state.outcome.clone(),
    })
}

fn act(state: &mut BattleState, index: usize, events: &mut Vec<BattleEvent>) {
    if !state.units[index].is_alive() {
        return;
    }
    state.units[index].attack_cooldown = state.units[index].attack_cooldown.saturating_sub(1);
    match decide(state, index) {
        Action::Idle => {}
        Action::Move(to) => state.units[index].position = to,
        Action::Attack(target) => attack(state, index, target, events),
    }
}

fn attack(state: &mut BattleState, index: usize, target: usize, events: &mut Vec<BattleEvent>) {
    let (attacker_stats, defender_stats) = (state.units[index].stats, state.units[target].stats);
    let chance = hit_chance(
        state.config.base_hit_chance,
        &attacker_stats,
        &defender_stats,
    );
    let hit = state.rng.next_unit() < chance;
    let dealt = if hit {
        damage(&attacker_stats, &defender_stats).min(state.units[target].hp)
    } else {
        0
    };
    state.units[target].hp -= dealt;
    state.units[index].attack_cooldown = state.config.attack_interval_ticks;
    events.push(BattleEvent::Attacked {
        attacker: state.units[index].id,
        target: state.units[target].id,
        hit,
        damage: dealt,
        target_hp: state.units[target].hp,
    });
    if hit && state.units[target].hp == 0 {
        events.push(BattleEvent::Defeated {
            unit: state.units[target].id,
        });
    }
}

fn frame(state: &BattleState) -> Vec<UnitFrame> {
    state
        .units
        .iter()
        .map(|u| UnitFrame {
            id: u.id,
            side: u.side,
            position: u.position,
            hp: u.hp,
            mp: u.mp,
        })
        .collect()
}
