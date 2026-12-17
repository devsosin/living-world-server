//! 정책에 따른 이번 틱 행동 결정. 상태는 바꾸지 않는다.

use super::nearest_enemy;
use super::target::choose;
use crate::battle::constants::{RANGE_EPSILON, RANGE_RULE_VERSION, RANGED_RETREAT_MARGIN};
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

/// 도주 중인 표적을 쫓는다: 공격이 준비돼 있고 한 걸음 안이면 붙으며 곧바로 치고, 아니면 따라붙는다.
/// 도망치는 쪽이 먼저 움직여 벌려 놓으므로, 같은 틱에 붙는 한 걸음까지는 사거리로 본다.
fn chase(state: &BattleState, index: usize, target: usize, distance: f64) -> Action {
    let unit = &state.units[index];
    let range = unit.attack_range;
    let reach = range + unit.step_distance(&state.config);
    if unit.attack_cooldown == 0 && distance <= reach + RANGE_EPSILON {
        return Action::Attack(target);
    }
    let target_pos = state.units[target].position;
    Action::Move(
        unit.position
            .step_toward(target_pos, unit.step_distance(&state.config), range),
    )
}

/// 이 유닛(`index`)의 이번 틱 행동. 자동 행동은 일반 공격만 한다 (스킬은 플레이어 입력으로만).
/// 플레이어 캐릭터는 예전처럼 임계 아래에서 곧바로 가장자리로 물러난다 (전투 종료 `Fled`).
/// 비플레이어 유닛의 도주는 `flee::roll_flee` 가 확률로 정한다 (D-016).
pub(in crate::battle) fn decide(state: &BattleState, index: usize) -> Action {
    let unit = &state.units[index];
    if unit.fleeing {
        let edge = state.config.nearest_edge_point(unit.position);
        let step = unit.flee_step_distance(&state.config);
        return Action::Move(unit.position.step_toward(edge, step, 0.0));
    }
    let Some(target) = choose(state, index) else {
        return Action::Idle;
    };
    let target_pos = state.units[target].position;
    let range = unit.attack_range;
    let distance = unit.position.distance(target_pos);
    if state.units[target].fleeing {
        return chase(state, index, target, distance);
    }
    let retreating = unit.is_player_character && unit.hp_ratio() < unit.policy.retreat_below;
    if retreating && !state.config.in_flee_zone(unit.position) {
        let edge = state.config.nearest_edge_point(unit.position);
        let step = unit.step_distance(&state.config);
        return Action::Move(unit.position.step_toward(edge, step, 0.0));
    }
    let in_range = distance <= range + RANGE_EPSILON;
    if in_range {
        if unit.attack_cooldown == 0 {
            return Action::Attack(target);
        }
        return keep_distance(state, index).unwrap_or(Action::Idle);
    }
    if retreating {
        return Action::Idle;
    }
    let near_enough = unit
        .policy
        .engage_distance
        .is_none_or(|d| unit.position.distance(target_pos) <= d);
    if near_enough {
        Action::Move(unit.position.step_toward(
            target_pos,
            unit.step_distance(&state.config),
            range,
        ))
    } else {
        Action::Idle
    }
}

/// 원거리 유닛(사거리가 근접보다 긴 유닛)이 공격 대기 중에 근접 적이 붙었을 때 한 걸음 물러난다 (D-903, 규칙 24).
/// 맵 경계와 도주 구역 안쪽 여백을 지키고, 물러나도 거리가 벌어지지 않으면(가장자리에 몰림) 제자리에서 기다린다.
/// 공격이 준비되면 물러나지 않고 쏘므로 근접 적에게 공격 기회를 빼앗기지 않는다.
fn keep_distance(state: &BattleState, index: usize) -> Option<Action> {
    let unit = &state.units[index];
    let melee = state.config.melee_range + RANGE_EPSILON;
    if state.rule_version < RANGE_RULE_VERSION || unit.attack_range <= melee {
        return None;
    }
    let threat = &state.units[nearest_enemy(state, index)?];
    let away_from = unit.position.distance(threat.position);
    if away_from > melee {
        return None;
    }
    let step = unit.step_distance(&state.config);
    let margin = state.config.flee_zone_width + RANGED_RETREAT_MARGIN;
    let away = unit.position.step_away(threat.position, step);
    let inside = Vec2::new(
        away.x.clamp(margin, state.config.map_width - margin),
        away.y.clamp(margin, state.config.map_height - margin),
    );
    (inside.distance(threat.position) > away_from + step / 2.0).then_some(Action::Move(inside))
}
