//! 포획 몬스터 유대감 사건을 상태에 반영하고 `bond_changed` 를 남기는 공통 길 (전투 정산·일일 정산이 같이 쓴다).

use living_world_domain::EntityId;
use living_world_protocol::{BondReason, EventBody};
use living_world_rules::bond::{BondEvent, apply_bond_event};

use super::emit::emit;
use crate::world::types::WorldState;

/// 유대감 사건을 반영하고 실제로 변했을 때만 `bond_changed` 를 남긴다 (포획 몬스터가 아니면 아무것도 안 한다).
pub(super) fn apply(state: &mut WorldState, id: EntityId, event: BondEvent) {
    let Some(unit) = state.army.get_mut(id) else {
        return;
    };
    let name = unit.name.clone();
    let Some(change) = apply_bond_event(unit, event) else {
        return;
    };
    if change.delta == 0 {
        return;
    }
    let reason = match event {
        BondEvent::BattleWon => BondReason::BattleWon,
        BondEvent::Fed => BondReason::Fed,
        BondEvent::FeedAction => BondReason::FeedAction,
        BondEvent::Downed => BondReason::Downed,
        BondEvent::Starved => BondReason::Starved,
    };
    let text = if change.delta > 0 {
        format!("{name}의 유대감이 {} 올랐다.", change.delta)
    } else {
        format!("{name}의 유대감이 {} 내려갔다.", -change.delta)
    };
    emit(
        state,
        text,
        EventBody::BondChanged {
            unit_id: id,
            delta: change.delta,
            bond: change.bond,
            reason,
        },
    );
}
