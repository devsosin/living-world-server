//! 포획 몬스터 유대감 사건을 상태에 반영하고 `bond_changed` 를 남기는 공통 길 (전투 정산·일일 정산이 같이 쓴다).

use living_world_domain::EntityId;
use living_world_protocol::{BondReason, EventBody};
use living_world_rules::bond::{BondEvent, apply_bond_event_boosted};
use living_world_rules::leadership::{CommandKind, bond_gain_percent};

use super::emit::emit;
use crate::world::types::WorldState;

/// 유대감 사건을 반영하고 실제로 변했을 때만 `bond_changed` 를 남긴다 (포획 몬스터가 아니면 아무것도 안 한다).
pub(super) fn apply(state: &mut WorldState, id: EntityId, event: BondEvent) {
    apply_led(state, id, event, 0.0, 0);
}

/// 통솔 `led`(`λ × s`)만큼 상승 폭을 키워 반영한다 (design/34 H-2: 포획 몬스터 유대감 `+20% × λs`). `salt`(전투 번호·게임 날짜)는 소수부 올림을 정하는 재생 가능한 수다.
pub(super) fn apply_led(
    state: &mut WorldState,
    id: EntityId,
    event: BondEvent,
    led: f64,
    salt: u64,
) {
    let Some(unit) = state.army.get_mut(id) else {
        return;
    };
    let name = unit.name.clone();
    let factor = bond_gain_percent(CommandKind::Tamed, led);
    let Some(change) = apply_bond_event_boosted(unit, event, factor, roll(id, salt)) else {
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

/// 소수부 올림을 정하는 0 이상 1 미만의 수: 유닛 ID 와 `salt` 에서 정해 같은 기록이면 같다 (SplitMix64 마무리).
fn roll(id: EntityId, salt: u64) -> f64 {
    let mut x = id.0 ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}
