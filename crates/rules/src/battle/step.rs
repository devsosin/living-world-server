//! 고정 틱 진행.

use super::ally_skill;
use super::attack::{damage_at, hit_chance_at};
use super::autopilot;
use super::constants::{CERTAIN_BASIS_POINTS, CRITICAL_DAMAGE_PERCENT, INITIATIVE_RULE_VERSION};
use super::direct;
use super::enemy_skill;
use super::errors::BattleError;
use super::events::{BattleEvent, TickResult, UnitFrame};
use super::flee::roll_flee;
use super::initiative;
use super::input::{BattleCommand, validate_command};
use super::logged::LoggedCommand;
use super::outcome::judge;
use super::policy::{Action, decide};
use super::record::{record_damage, unit_records};
use super::state::BattleState;
use super::state::Combatant;
use super::types::Tick;
use super::unit_skill;
use super::withdraw::{self, check_withdrawal};
use crate::random::RandomSource;

/// 플레이어가 하나인 전투를 한 틱 진행한다 (`step_logged` 의 짧은 꼴). `commands` 는 그 플레이어 캐릭터의 입력이다.
pub fn step(
    state: &mut BattleState,
    commands: &[(Tick, BattleCommand)],
) -> Result<TickResult, BattleError> {
    let due = commands
        .iter()
        .map(|&(tick, command)| LoggedCommand::solo(tick, command));
    advance(state, due)
}

/// 전투를 한 틱 진행한다. `commands` 중 이번 틱에 붙은 것만 낸 플레이어 캐릭터의 입력으로 검증해
/// 적용·기록한다 (거부된 것은 `rejected` 에만 남는다). 명령은 유닛 행동보다 먼저 적용한다.
/// 유닛은 민첩 순(26 부터, 동률은 시드 해시. 25 이하는 목록 순서)으로 행동하고, 난수는 일반 공격마다 한 번 뽑는다.
pub fn step_logged(
    state: &mut BattleState,
    commands: &[LoggedCommand],
) -> Result<TickResult, BattleError> {
    advance(state, commands.iter().copied())
}

/// 한 틱: 명령 → 자동 조종 → 유닛 행동 → 판정. 명령은 이번 틱 것만 걸러 쓴다.
fn advance(
    state: &mut BattleState,
    commands: impl Iterator<Item = LoggedCommand>,
) -> Result<TickResult, BattleError> {
    if state.is_finished() {
        return Err(BattleError::AlreadyFinished);
    }
    state.tick += 1;
    let tick = state.tick;

    let mut events = Vec::new();
    let mut rejected = Vec::new();
    for logged in commands.filter(|logged| logged.tick == tick) {
        // 낸 사람을 밝히지 않은 명령은 (유일한) 플레이어 캐릭터의 것이다.
        let Some(actor) = logged.actor.or_else(|| {
            let player = state.units.iter().find(|u| u.is_player_character);
            player.map(|u| u.id)
        }) else {
            continue;
        };
        match validate_command(state, actor, &logged.command) {
            Ok(accepted) => {
                state.command_log.push(logged);
                if let Some(player) = state.units.iter().position(|u| u.id == actor) {
                    direct::apply(state, player, accepted, &mut events);
                }
            }
            Err(error) => rejected.push((logged.command, error)),
        }
    }
    autopilot::act(state, &mut events);
    state.spatial.rebuild(&state.units);
    let order = if state.rule_version >= INITIATIVE_RULE_VERSION {
        initiative::order(state)
    } else {
        (0..state.units.len()).collect()
    };
    for index in order {
        act(state, index, &mut events);
    }
    withdraw::leave_players(state, &mut events);
    state.spatial.retire();
    state.outcome = judge(state);
    let records = state
        .outcome
        .as_ref()
        .map(|outcome| unit_records(state, outcome))
        .unwrap_or_default();
    Ok(TickResult {
        tick,
        events,
        units: frame(state),
        rejected,
        records,
        outcome: state.outcome.clone(),
    })
}

fn act(state: &mut BattleState, index: usize, events: &mut Vec<BattleEvent>) {
    if !state.units[index].is_active() {
        return;
    }
    let unit = &mut state.units[index];
    unit.tick_attack_cooldown();
    unit.guard_ticks = unit.guard_ticks.saturating_sub(1);
    unit.cooldowns.tick_down();
    roll_flee(state, index);
    if enemy_skill::act(state, index, events) || ally_skill::act(state, index, events) {
        check_withdrawal(state, index, events);
        return;
    }
    let action = match direct::decide(state, index) {
        Some(action) => action,
        None => unit_skill::charge(state, index, events).unwrap_or_else(|| decide(state, index)),
    };
    match action {
        Action::Idle => {}
        Action::Move(to) => {
            let (side, from) = (state.units[index].side, state.units[index].position);
            state.units[index].position = to;
            state.spatial.moved(index, side, from, to);
            direct::arrive(state, index);
        }
        Action::Attack(target) => {
            let power = unit_skill::attack_power(state, index, target, events);
            attack(state, index, target, power, events);
        }
    }
    check_withdrawal(state, index, events);
}

/// 일반 공격. `power_percent` 는 공격력 대비 % (보통 100, 고유 스킬이 올린다).
fn attack(
    state: &mut BattleState,
    index: usize,
    target: usize,
    power_percent: u64,
    events: &mut Vec<BattleEvent>,
) {
    let (mut attacker_stats, defender_stats) = (
        state.units[index].stats,
        state.units[target].effective_stats(),
    );
    attacker_stats.attack =
        u32::try_from(u64::from(attacker_stats.attack) * power_percent / 100).unwrap_or(u32::MAX);
    let chance = hit_chance_at(
        state.rule_version,
        state.config.base_hit_chance,
        &attacker_stats,
        &defender_stats,
    );
    let hit = state.rng.next_unit() < chance;
    // 치명타는 명중한 공격에서만, 확률이 있는 유닛만 난수를 한 번 더 뽑는다 (없으면 기존 난수 흐름 그대로, V2-A).
    let crit_chance = crit_chance(&state.units[index]);
    let critical = hit && crit_chance > 0.0 && state.rng.next_unit() < crit_chance;
    let dealt = if hit {
        let mut raw = damage_at(state.rule_version, &attacker_stats, &defender_stats);
        if critical {
            raw = u32::try_from(u64::from(raw) * CRITICAL_DAMAGE_PERCENT / 100).unwrap_or(u32::MAX);
        }
        raw.min(state.units[target].hp)
    } else {
        0
    };
    record_damage(state, index, target, dealt);
    if hit {
        state.units[index].counters.attack_hits += 1;
        state.units[target].counters.hits_taken += 1;
    } else {
        state.units[target].counters.evades += 1;
    }
    state.units[index].attack_cooldown = state.config.attack_interval_ticks;
    events.push(BattleEvent::Attacked {
        attacker: state.units[index].id,
        target: state.units[target].id,
        hit,
        damage: dealt,
        critical,
        target_hp: state.units[target].hp,
    });
    if hit && state.units[target].hp == 0 {
        events.push(BattleEvent::Defeated {
            unit: state.units[target].id,
        });
    }
}

/// 치명타 확률: 능력치(민첩) 부분(상한 45% 는 식 쪽 `MAX_CRIT_BASIS_POINTS`)과 특성 부분의 합. 특성은 100% 까지 줄 수 있어 합은 100% 로 자른다.
fn crit_chance(unit: &Combatant) -> f64 {
    let basis_points = unit
        .crit_basis_points
        .saturating_add(unit.traits.crit_points.saturating_mul(100))
        .min(CERTAIN_BASIS_POINTS);
    f64::from(basis_points) / 10_000.0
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
            withdrawn: u.is_withdrawn(),
            fleeing: u.fleeing && !u.is_withdrawn(),
            cooldowns: u.cooldowns.active(),
        })
        .collect()
}
