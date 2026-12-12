//! 정책에 따른 이번 틱 행동 결정. 상태는 바꾸지 않는다.

use super::target::choose;
use crate::battle::constants::RANGE_EPSILON;
use crate::battle::geometry::Vec2;
use crate::battle::state::BattleState;

/// 유닛이 이번 틱에 하기로 한 행동.
pub(in crate::battle) enum Action {
    Idle,
    /// 대상 유닛 인덱스에게 일반 공격.
    Attack(usize),
    /// 새 위치로 이동.
    Move(Vec2),
}

/// 이 유닛(`index`)의 이번 틱 행동. 자동 행동은 일반 공격만 한다 (스킬은 플레이어 입력으로만).
pub(in crate::battle) fn decide(state: &BattleState, index: usize) -> Action {
    let unit = &state.units[index];
    let Some(target) = choose(state, index) else {
        return Action::Idle;
    };
    let target_pos = state.units[target].position;
    let range = state.config.melee_range;
    let in_range = unit.position.distance(target_pos) <= range + RANGE_EPSILON;
    if unit.hp_ratio() < unit.policy.retreat_below && !state.config.in_flee_zone(unit.position) {
        let edge = state.config.nearest_edge_point(unit.position);
        return Action::Move(
            unit.position
                .step_toward(edge, state.config.step_distance(), 0.0),
        );
    }
    if in_range {
        return if unit.attack_cooldown == 0 {
            Action::Attack(target)
        } else {
            Action::Idle
        };
    }
    if unit.hp_ratio() < unit.policy.retreat_below {
        return Action::Idle;
    }
    let near_enough = unit
        .policy
        .engage_distance
        .is_none_or(|d| unit.position.distance(target_pos) <= d);
    if near_enough {
        Action::Move(
            unit.position
                .step_toward(target_pos, state.config.step_distance(), range),
        )
    } else {
        Action::Idle
    }
}
