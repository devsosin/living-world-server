//! 포획 개체 정산: 자리가 있으면 부대에 편입하고, 가득 차면 보류하며, 보류가 넘치면 자동 방생한다.

use living_world_domain::EntityId;
use living_world_domain::unit::{PENDING_LIMIT, PendingTamed, Unit};
use living_world_protocol::{EventBody, StateChangeCause};
use living_world_rules::army::settle_tamed;
use living_world_rules::capture::TamedMonster;

use super::super::emit::emit;
use super::super::narration;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 이름을 알 수 없는 개체를 가리키는 말.
const UNKNOWN_NAME: &str = "개체";

/// 이 전투의 포획 개체를 정산해 부대·보류 목록을 바꾸고 개체마다 이벤트를 남긴다.
/// 이미 지급한 개체는 장부(`tames`)가 막는다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport) {
    let tamed = report.state.tamed();
    if tamed.is_empty() {
        return;
    }
    let before = state.pending.clone();
    let result = settle_tamed(
        &state.army,
        &state.pending,
        tamed,
        &state.catalog.species,
        &state.catalog.variant_traits,
        &mut state.tames,
    );
    state.army = result.army;
    state.pending = result.pending;
    for id in result.enlisted {
        if let Some(unit) = state.army.get(id).cloned() {
            let text = narration::unit_enlisted(
                display_name(&unit),
                state.army.used_slots(),
                state.army.capacity(),
            );
            emit(state, text, EventBody::UnitEnlisted { unit });
        }
    }
    for id in result.held {
        if let Some(unit) = state.pending.get(id) {
            let held = state.pending.units().len();
            let text = narration::tamed_pending(display_name(unit), held, PENDING_LIMIT);
            emit(
                state,
                text,
                cause(StateChangeCause::TamedPending { unit_id: id }),
            );
        }
    }
    for id in result.auto_released {
        let name = released_name(state, &before, tamed, id);
        let text = narration::pending_auto_released(&name, PENDING_LIMIT);
        emit(
            state,
            text,
            cause(StateChangeCause::PendingAutoReleased { unit_id: id }),
        );
    }
}

/// 알림에 쓰는 이름: 특이 이상 개체는 칭호 ("외눈 늑대"), 아니면 종 이름.
fn display_name(unit: &Unit) -> &str {
    unit.growth
        .variant
        .as_ref()
        .and_then(|variant| variant.title.as_deref())
        .unwrap_or(&unit.name)
}

fn cause(cause: StateChangeCause) -> EventBody {
    EventBody::StateChanged { cause }
}

/// 자동 방생된 개체의 이름: 정산 전 보류 목록, 아니면 이번 포획분의 종 이름.
fn released_name(
    state: &WorldState,
    before: &PendingTamed,
    tamed: &[TamedMonster],
    id: EntityId,
) -> String {
    if let Some(unit) = before.get(id) {
        return unit.name.clone();
    }
    tamed
        .iter()
        .find(|monster| monster.id == id)
        .and_then(|monster| monster.species.as_ref())
        .and_then(|species| state.catalog.species(species))
        .map_or_else(|| UNKNOWN_NAME.to_owned(), |species| species.name.clone())
}
