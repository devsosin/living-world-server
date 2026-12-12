//! 스냅샷 조회.

use std::sync::Arc;

use living_world_protocol::{Snapshot, WorldClock};

use super::settle::settle_due;
use super::view;
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;

/// 지금의 확정 상태, 가능한 행동, 마지막 이벤트 순번.
pub(in crate::world) async fn snapshot(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
) -> Result<Snapshot, WorldError> {
    store
        .run(move |state| {
            let now = clock.now();
            settle_due(state, now.game_time);
            Snapshot {
                seq: state.events.last_seq(),
                state_version: state.state_version,
                clock: WorldClock {
                    game_time_seconds: now.game_time,
                    time_scale: now.time_scale,
                    server_time_ms: now.server_time_ms,
                },
                map: state.map.clone(),
                character: state.character.clone(),
                army: state.army.clone(),
                pending_tamed: state.pending.clone(),
                tactic: state.tactic,
                movement: view::movement_view(state, now.game_time),
                encounter: state.encounter.clone(),
                available_actions: view::available_ids(state, now.game_time),
            }
        })
        .await
}
