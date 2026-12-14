//! 한 단계 해결: 명령 → 유효 전력 → 손실·사기 → 전선 → 종료 판정.

use std::cmp::Ordering;

use super::casualties::{Edge, apply_damage, update_morale};
use super::constants::{
    FRONT_MAX, FRONT_STEP, LOSS_JITTER, LOSS_RATE, MAX_PHASES, PERMILLE, PRESS_DAMAGE_TAKEN,
    PURSUIT_RATE,
};
use super::power::{scale, side_power};
use super::report::{WarReport, squad_reports};
use super::types::{SideOrders, Stance, WarOrders, WarOutcome, WarSide, WarState};
use crate::random::RandomSource;

/// 명령만으로 끝나는 경우.
#[derive(Debug, Clone, Copy)]
enum Ending {
    AttackerRetreats,
    DefenderRetreats,
    BothRetreat,
    Truce,
}

impl Ending {
    fn outcome(self) -> WarOutcome {
        match self {
            Ending::AttackerRetreats => WarOutcome::DefenseHeld,
            Ending::DefenderRetreats => WarOutcome::Occupied,
            Ending::BothRetreat | Ending::Truce => WarOutcome::Truce,
        }
    }
}

/// 전쟁을 한 단계 진행한 새 상태와 보고를 돌려준다. 입력 상태는 바꾸지 않는다.
/// 이미 끝난 전쟁은 그대로(난수 소비 없음). 난수는 진행하는 단계마다 정확히 둘(공격측, 방어측 손실)을 쓴다.
pub fn step(
    state: &WarState,
    orders: &WarOrders,
    rng: &mut dyn RandomSource,
) -> (WarState, WarReport) {
    if state.is_over() {
        return (state.clone(), WarReport::build(state, [0, 0], Vec::new()));
    }
    let mut next = state.clone();
    next.phase += 1;
    let attacker_power = side_power(
        &state.attacker,
        &state.defender,
        state.terrain,
        false,
        orders.attacker,
    );
    let defender_power = side_power(
        &state.defender,
        &state.attacker,
        state.terrain,
        true,
        orders.defender,
    );
    let rolls = [jitter(rng), jitter(rng)];
    let attacker_hit = damage(defender_power, rolls[0], orders.attacker);
    let defender_hit = damage(attacker_power, rolls[1], orders.defender);

    let ending = ending_by_orders(orders);
    let (attacker_damage, defender_damage) = match ending {
        // 후퇴하는 쪽만 추격 손실을 입는다.
        Some(Ending::AttackerRetreats) => (scale(defender_power, PURSUIT_RATE), 0),
        Some(Ending::DefenderRetreats) => (0, scale(attacker_power, PURSUIT_RATE)),
        Some(Ending::Truce | Ending::BothRetreat) => (0, 0),
        None => (attacker_hit, defender_hit),
    };
    let before = (troops_of(&next.attacker), troops_of(&next.defender));
    let (attacker_lost, attacker_squads) = apply_damage(&mut next.attacker, attacker_damage);
    let (defender_lost, defender_squads) = apply_damage(&mut next.defender, defender_damage);
    if ending.is_none() {
        update_morale(
            &mut next.attacker,
            &before.0,
            &attacker_squads,
            edge_of(attacker_power, defender_power),
        );
        update_morale(
            &mut next.defender,
            &before.1,
            &defender_squads,
            edge_of(defender_power, attacker_power),
        );
        next.front = shift_front(next.front, attacker_power, defender_power);
    }
    next.outcome = match ending {
        Some(ending) => Some(ending.outcome()),
        None => outcome_after_combat(&next),
    };
    let mut squads = squad_reports(&next.attacker, &attacker_squads);
    squads.extend(squad_reports(&next.defender, &defender_squads));
    let report = WarReport::build(&next, [attacker_lost, defender_lost], squads);
    (next, report)
}

/// 전투 없이 전쟁을 끝낸다 (기한이 닿았을 때의 휴전 등). 이미 끝난 전쟁은 그대로 둔다. 난수를 쓰지 않는다.
pub fn conclude(state: &WarState, outcome: WarOutcome) -> (WarState, WarReport) {
    let mut next = state.clone();
    if next.outcome.is_none() {
        next.outcome = Some(outcome);
    }
    let report = WarReport::build(&next, [0, 0], Vec::new());
    (next, report)
}

fn ending_by_orders(orders: &WarOrders) -> Option<Ending> {
    match (orders.attacker.stance, orders.defender.stance) {
        (Stance::Retreat, Stance::Retreat) => Some(Ending::BothRetreat),
        (Stance::Retreat, _) => Some(Ending::AttackerRetreats),
        (_, Stance::Retreat) => Some(Ending::DefenderRetreats),
        (Stance::Truce, Stance::Truce) => Some(Ending::Truce),
        _ => None,
    }
}

/// 전투 뒤 종료 판정: 전멸·전선 끝·단계 상한.
fn outcome_after_combat(state: &WarState) -> Option<WarOutcome> {
    if state.attacker.active_troops() == 0 {
        return Some(WarOutcome::DefenseHeld);
    }
    if state.defender.active_troops() == 0 || state.front >= FRONT_MAX {
        return Some(WarOutcome::Occupied);
    }
    if state.front <= 0 {
        return Some(WarOutcome::DefenseHeld);
    }
    (state.phase >= MAX_PHASES).then_some(WarOutcome::Truce)
}

/// 이 단계에 `enemy_power` 가 만드는 손실. 받는 쪽이 강공이면 늘고, 난수로 ±`LOSS_JITTER` 흔들린다.
fn damage(enemy_power: u64, roll: u64, own: SideOrders) -> u64 {
    let mut damage = scale(scale(enemy_power, LOSS_RATE), roll);
    if own.stance == Stance::Press {
        damage = scale(damage, PRESS_DAMAGE_TAKEN);
    }
    damage
}

/// 천분율 손실 배수: 1.0 ± `LOSS_JITTER`.
fn jitter(rng: &mut dyn RandomSource) -> u64 {
    let spread = (rng.next_unit() * (2 * LOSS_JITTER) as f64) as u64;
    PERMILLE - LOSS_JITTER + spread.min(2 * LOSS_JITTER)
}

/// 전력 차이만큼 전선이 밀린다 (공격측이 세면 위로).
fn shift_front(front: i64, attacker_power: u64, defender_power: u64) -> i64 {
    let total = attacker_power + defender_power;
    if total == 0 {
        return front;
    }
    let diff = i64::try_from(attacker_power).unwrap_or(i64::MAX)
        - i64::try_from(defender_power).unwrap_or(i64::MAX);
    let total = i64::try_from(total).unwrap_or(i64::MAX);
    (front + diff * FRONT_STEP / total).clamp(0, FRONT_MAX)
}

fn troops_of(side: &WarSide) -> Vec<u32> {
    side.squads.iter().map(|squad| squad.troops).collect()
}

/// `own` 가 `other` 보다 센가.
fn edge_of(own: u64, other: u64) -> Edge {
    match own.cmp(&other) {
        Ordering::Greater => Edge::Ahead,
        Ordering::Equal => Edge::Even,
        Ordering::Less => Edge::Behind,
    }
}
