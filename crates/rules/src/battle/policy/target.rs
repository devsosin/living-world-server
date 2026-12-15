//! 대상 선택. 같은 점수면 앞선 유닛이라 결과가 결정적이다.

use super::data::TargetRule;
use crate::battle::geometry::Vec2;
use crate::battle::state::BattleState;
use crate::battle::types::Side;

/// 이 유닛(`index`)이 정책에 따라 고른 대상.
pub(in crate::battle) fn choose(state: &BattleState, index: usize) -> Option<usize> {
    let unit = &state.units[index];
    let rule = match unit.policy.protect_player_below {
        Some(below) if endangered_player(state, index).is_some_and(|r| r < below) => {
            TargetRule::Threat
        }
        _ => unit.policy.target,
    };
    pick(state, index, rule)
}

/// 살아 있는 가장 가까운 적.
pub(in crate::battle) fn nearest_enemy(state: &BattleState, index: usize) -> Option<usize> {
    pick(state, index, TargetRule::Nearest)
}

fn pick(state: &BattleState, index: usize, rule: TargetRule) -> Option<usize> {
    let me = &state.units[index];
    let anchor = match rule {
        TargetRule::Threat => ally_player(state, index).unwrap_or(me.position),
        _ => me.position,
    };
    let mut best: Option<(usize, (u32, f64))> = None;
    for (i, other) in state.units.iter().enumerate() {
        if other.side == me.side || !other.is_active() {
            continue;
        }
        let key = match rule {
            TargetRule::LowestHp => (other.hp, me.position.distance(other.position)),
            _ => (0, anchor.distance(other.position)),
        };
        let better = best.is_none_or(|(_, b)| key.0 < b.0 || (key.0 == b.0 && key.1 < b.1));
        if better {
            best = Some((i, key));
        }
    }
    best.map(|(i, _)| i)
}

fn ally_player(state: &BattleState, index: usize) -> Option<Vec2> {
    let me = &state.units[index];
    state
        .units
        .iter()
        .find(|u| u.is_player_character && u.side == me.side && u.is_active())
        .map(|u| u.position)
}

/// 지킬 플레이어 캐릭터의 HP 비율. 플레이어 본인이거나 적 진영이면 `None`.
fn endangered_player(state: &BattleState, index: usize) -> Option<f64> {
    let me = &state.units[index];
    if me.is_player_character || me.side != Side::Allied {
        return None;
    }
    state
        .units
        .iter()
        .find(|u| u.is_player_character && u.is_alive())
        .map(|u| u.hp_ratio())
}
