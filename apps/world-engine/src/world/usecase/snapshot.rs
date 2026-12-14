//! 스냅샷 조회.

use std::sync::Arc;

use living_world_protocol::{ArmyView, CharacterView, EventSeq, PendingLoot, Snapshot, WorldClock};

use super::settle::settle_due;
use super::{nearby, recovery, rest, resume, view};
use crate::clock::{Clock, ClockReading};
use crate::world::errors::WorldError;
use crate::world::faction::world_view;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 지금의 확정 상태, 가능한 행동, 마지막 이벤트 순번.
pub(in crate::world) async fn snapshot(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
) -> Result<Snapshot, WorldError> {
    store
        .run(move |state| {
            let now = clock.now();
            settle_due(state, now.game_time);
            build(state, now)
        })
        .await
}

/// 액터 안에서 지금 상태의 스냅샷을 만든다 (만기 작업은 먼저 처리해 둔다).
pub(super) fn build(state: &WorldState, now: ClockReading) -> Snapshot {
    Snapshot {
        seq: state.events.last_seq(),
        state_version: state.state_version,
        clock: WorldClock {
            game_time_seconds: now.game_time,
            time_scale: now.time_scale,
            server_time_ms: now.server_time_ms,
        },
        map: state.map.clone(),
        character: CharacterView::from(&recovery::character_at(state, now.game_time)),
        army: ArmyView::from(&recovery::army_at(state, now.game_time)),
        pending_tamed: state.pending.clone(),
        tactic: state.tactic,
        movement: view::movement_view(state, now.game_time),
        encounter: state.encounter.clone(),
        available_actions: view::available_ids(state, now.game_time),
        world: Some(world_view(&state.politics, state.character.id)),
        nearby: nearby::view(state, now.game_time),
        rest: rest::view(state),
        paused_move: resume::paused_view(state),
        catalog: None,
        pending_loot: pending_loot_view(state),
        places: None,
        dungeon: None,
        dungeon_entrances: Vec::new(),
        shop: None,
        tavern: None,
    }
}

/// 보류 전리품의 와이어 모양 (오래된 것부터).
fn pending_loot_view(state: &WorldState) -> Vec<PendingLoot> {
    state
        .pending_loot
        .iter()
        .map(|loot| PendingLoot {
            item: loot.item.clone(),
            count: loot.count,
            gained_seq: EventSeq(loot.gained_seq),
        })
        .collect()
}
