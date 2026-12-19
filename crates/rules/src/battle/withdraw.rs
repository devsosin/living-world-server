//! 가장자리 이탈: 도주 중인 비플레이어 유닛이 도주 구역에 닿으면 전투를 떠난다. 공동 전투에서는 플레이어 캐릭터도 (개인 도주).

use super::events::BattleEvent;
use super::flee::lose_morale_to_ally_loss;
use super::state::BattleState;

/// `index` 유닛이 도주 중이면서 도주 구역 안이면 이탈시킨다. 이탈한 유닛은 HP 를 그대로 두고
/// 이후 틱에서 행동·표적·판정에서 빠진다. 같은 편 유닛의 사기는 깎인다.
/// 플레이어 캐릭터는 이 길로 이탈하지 않는다: 하나뿐이면 도주가 전투 종료이고, 여럿이면 `leave_players` 가 맡는다.
pub(super) fn check_withdrawal(
    state: &mut BattleState,
    index: usize,
    events: &mut Vec<BattleEvent>,
) {
    let unit = &state.units[index];
    if unit.is_active() && unit.fleeing && state.config.in_flee_zone(unit.position) {
        let (id, side) = (unit.id, unit.side);
        events.push(BattleEvent::Withdrew { unit: id });
        state.units[index].withdrawn_at = Some(state.tick);
        state.spatial.left(&state.units, side);
        lose_morale_to_ally_loss(state, side, index);
    }
}

/// 공동 전투에서 도주 구역에 닿은 플레이어 캐릭터는 그 사람만 전투를 떠난다: 그 캐릭터가 거느린 유닛도 함께 이탈한다
/// (D-188: 도주는 개인, 부대 동반). 플레이어가 하나인 전투는 이탈이 아니라 도주 종료(`judge`)라 아무것도 하지 않는다.
pub(super) fn leave_players(state: &mut BattleState, events: &mut Vec<BattleEvent>) {
    if !state.joint {
        return;
    }
    let leaving: Vec<_> = state
        .units
        .iter()
        .filter(|u| u.is_player_character && u.is_active() && state.config.in_flee_zone(u.position))
        .filter_map(|u| u.owner)
        .collect();
    for owner in leaving {
        let followers: Vec<usize> = state
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.owner == Some(owner) && u.is_active())
            .map(|(index, _)| index)
            .collect();
        for index in followers {
            let (id, side) = (state.units[index].id, state.units[index].side);
            events.push(BattleEvent::Withdrew { unit: id });
            state.units[index].withdrawn_at = Some(state.tick);
            state.spatial.left(&state.units, side);
        }
    }
}
