//! 자동 행동: 가장 가까운 적에게 접근해 일반 공격. 프리셋은 후퇴 임계만 바꾼다.
//! (프리셋별 우선순위 표는 server#10, 직접 입력은 `direct.rs`)

use living_world_domain::unit::Tactic;

use super::constants::{
    RANGE_EPSILON, RETREAT_BELOW_ATTACK, RETREAT_BELOW_BALANCED, RETREAT_BELOW_RETREAT,
};
use super::geometry::Vec2;
use super::state::BattleState;
use super::types::Side;

/// 유닛이 이번 틱에 하기로 한 행동.
pub(super) enum Action {
    Idle,
    /// 대상 유닛 인덱스에게 일반 공격.
    Attack(usize),
    /// 새 위치로 이동.
    Move(Vec2),
}

/// 이 유닛(`index`)의 이번 틱 행동을 정한다. 상태는 바꾸지 않는다.
pub(super) fn decide(state: &BattleState, index: usize) -> Action {
    let unit = &state.units[index];
    let Some(target) = nearest_enemy(state, index) else {
        return Action::Idle;
    };
    let target_pos = state.units[target].position;
    let step = state.config.step_distance();
    if unit.hp_ratio() < retreat_below(unit.tactic) {
        let away_dx = if unit.side == Side::Allied { -1.0 } else { 1.0 };
        let moved = unit.position.step_away(target_pos, step, away_dx);
        return Action::Move(state.config.clamp_to_map(moved));
    }
    let range = state.config.melee_range;
    if unit.position.distance(target_pos) <= range + RANGE_EPSILON {
        if unit.attack_cooldown == 0 {
            Action::Attack(target)
        } else {
            Action::Idle
        }
    } else {
        Action::Move(unit.position.step_toward(target_pos, step, range))
    }
}

/// 살아 있는 가장 가까운 적. 거리가 같으면 앞선 유닛.
pub(super) fn nearest_enemy(state: &BattleState, index: usize) -> Option<usize> {
    let me = &state.units[index];
    let mut best: Option<(usize, f64)> = None;
    for (i, other) in state.units.iter().enumerate() {
        if other.side == me.side || !other.is_alive() {
            continue;
        }
        let d = me.position.distance(other.position);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

fn retreat_below(tactic: Tactic) -> f64 {
    match tactic {
        Tactic::Attack => RETREAT_BELOW_ATTACK,
        Tactic::Balanced => RETREAT_BELOW_BALANCED,
        Tactic::Retreat => RETREAT_BELOW_RETREAT,
    }
}
