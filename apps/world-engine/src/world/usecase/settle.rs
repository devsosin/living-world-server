//! 예약 작업 처리: 완료 시각이 된 이동 도착을 일반 행동과 같은 확정 경로(버전 증가·이벤트)로 확정한다.

use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::ids::EncounterTableId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{Encounter, EventBody, StateVersion};
use living_world_rules::movement::{current_move, roll_encounter};
use living_world_rules::random::RandomSource;

use super::{text, view};
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::repository::{JobKind, WorldStore};
use crate::world::types::WorldState;

/// 스케줄러가 액터에 보내는 명령: 지금까지 만기가 된 작업을 처리하고 다음 만기 시각을 돌려준다.
pub(in crate::world) async fn settle(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
) -> Result<Option<GameTime>, WorldError> {
    store
        .run(move |state| settle_due(state, clock.now().game_time))
        .await
}

/// `now` 까지 만기가 된 작업을 만기 순으로 처리한다. 다음 만기 시각을 돌려준다.
/// 행동·스냅샷도 먼저 이것을 불러, 스케줄러가 늦어도 요청이 낡은 위치를 보지 않는다.
pub(super) fn settle_due(state: &mut WorldState, now: GameTime) -> Option<GameTime> {
    while let Some(kind) = state.jobs.pop_due(now) {
        match kind {
            JobKind::MoveArrival => arrive(state),
        }
    }
    state.jobs.next_due()
}

/// 도착 확정: 위치를 목적지로, `state_version` + 1, `move_completed`, 조우가 나오면 `encounter_started`.
fn arrive(state: &mut WorldState) {
    let Ok(plan) = current_move(&state.map, &state.character.position) else {
        // 취소·갱신된 이동의 낡은 예약: 할 일이 없다.
        return;
    };
    let table = roll_encounter(&plan, &mut state.rng);
    state.character.position = Position::AtNode {
        location: plan.to.clone(),
    };
    state.state_version = StateVersion(state.state_version.0 + 1);
    let text = text::move_completed(&view::place_name(state, &plan.to));
    state.events.append(
        state.state_version,
        text,
        EventBody::MoveCompleted { location: plan.to },
    );
    if let Some(encounter) = table.and_then(|table| draw_encounter(state, &table)) {
        let text = text::encounter_started(&encounter.name);
        state.encounter = Some(encounter.clone());
        state.events.append(
            state.state_version,
            text,
            EventBody::EncounterStarted { encounter },
        );
    }
}

/// 테이블에서 가중치대로 종 하나를 뽑아 조우 상대를 만든다 (테이블·종이 목록에 없으면 `None`).
fn draw_encounter(state: &mut WorldState, table: &EncounterTableId) -> Option<Encounter> {
    let entries = &state.catalog.table(table)?.entries;
    let total: u32 = entries.iter().map(|entry| entry.weight).sum();
    if total == 0 {
        return None;
    }
    let mut pick = state.rng.next_unit() * f64::from(total);
    let chosen = entries.iter().find(|entry| {
        pick -= f64::from(entry.weight);
        pick < 0.0
    })?;
    let species = state.catalog.species(&chosen.species)?;
    let encounter = Encounter {
        id: EntityId(state.last_entity + 1),
        species: species.id.clone(),
        name: species.name.clone(),
        tameable: species.capturable,
    };
    state.last_entity += 1;
    Some(encounter)
}
