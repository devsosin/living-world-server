//! 예약 작업 처리: 완료 시각이 된 이동 도착을 일반 행동과 같은 확정 경로(버전 증가·이벤트)로 확정한다.

use std::sync::Arc;

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{EventBody, StateVersion};
use living_world_rules::movement::{arrival_checkpoint, current_move, roll_encounter};

use super::{encounter, text, view};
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
    while let Some((due, kind)) = state.jobs.pop_due(now) {
        match kind {
            JobKind::MoveArrival => arrive(state),
            JobKind::EncounterCheck => encounter::check(state, due),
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
    let table = arrival_checkpoint(&plan)
        .and_then(|checkpoint| roll_encounter(&plan, &checkpoint, &mut state.rng));
    state.jobs.cancel(JobKind::EncounterCheck);
    state.character.position = Position::AtNode {
        location: plan.to.clone(),
    };
    state.state_version = StateVersion(state.state_version.0 + 1);
    let text = text::move_completed(&view::place_name(state, &plan.to));
    state.events.append(
        state.state_version,
        text,
        EventBody::MoveCompleted {
            location: Some(plan.to),
            point: None,
        },
    );
    if let Some(table) = table {
        encounter::start_at_arrival(state, &table);
    }
}
