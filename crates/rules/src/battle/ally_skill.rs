//! 아군 부대 유닛(용병·병사)의 카탈로그 스킬 사용 (D-159 A). 유닛마다 정해진 순서 목록에서 틱마다 **처음 쓸 수 있는 스킬**
//! (MP·재사용 대기·적 스킬과 같은 조건)을 쓰고, 없으면 일반 공격이다. 난수를 쓰지 않는다.
//! 스킬은 일반 공격의 행동 슬롯을 쓴다. 쓴 MP 스킬은 `BattleCounters` 에 남아 마법 라인 주특기 카운터가 읽는다.

use super::enemy_skill::{cast, fits};
use super::events::BattleEvent;
use super::policy::choose_target;
use super::state::BattleState;
use super::types::Side;

/// 이 틱에 이 아군 유닛이 순서 목록의 스킬을 쓸 수 있으면 쓰고 `true`.
pub(super) fn act(state: &mut BattleState, index: usize, events: &mut Vec<BattleEvent>) -> bool {
    let unit = &state.units[index];
    if unit.side != Side::Allied
        || unit.is_player_character
        || unit.fleeing
        || unit.attack_cooldown > 0
        || unit.skill_order.is_empty()
    {
        return false;
    }
    let Some(target) = choose_target(state, index) else {
        return false;
    };
    let order = state.units[index].skill_order.clone();
    for skill in order {
        let unit = &state.units[index];
        let spec = skill.spec(&state.config);
        if unit.cooldowns.remaining(skill) == 0
            && unit.mp >= spec.mp_cost
            && fits(state, index, target, skill)
        {
            state.units[index].mp -= spec.mp_cost;
            cast(state, index, target, skill, events);
            return true;
        }
    }
    false
}
