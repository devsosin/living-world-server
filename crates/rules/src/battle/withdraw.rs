//! 가장자리 이탈: 후퇴 중인 비플레이어 유닛이 도주 구역에 닿으면 전투를 떠난다.

use super::events::BattleEvent;
use super::state::BattleState;

/// `index` 유닛이 후퇴 임계 아래이면서 도주 구역 안이면 이탈시킨다. 이탈한 유닛은 HP 를 그대로 두고
/// 이후 틱에서 행동·표적·판정에서 빠진다. 플레이어 캐릭터는 이탈하지 않는다 (도주는 전투 종료).
pub(super) fn check_withdrawal(
    state: &mut BattleState,
    index: usize,
    events: &mut Vec<BattleEvent>,
) {
    let unit = &state.units[index];
    let retreating = unit.hp_ratio() < unit.policy.retreat_below;
    if unit.is_active()
        && !unit.is_player_character
        && retreating
        && state.config.in_flee_zone(unit.position)
    {
        events.push(BattleEvent::Withdrew { unit: unit.id });
        state.units[index].withdrawn_at = Some(state.tick);
    }
}
