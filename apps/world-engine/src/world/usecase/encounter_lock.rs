//! 조우 잠금의 월드 쪽 연결 (SRV-75, D-190): 전투가 만들어질 때 상대 개체를 잠그고 끝나면 푼다.
//! 규칙은 `rules::encounter`, 장부는 `WorldState::locks`. 잠금은 저장하지 않는다.

use living_world_domain::EntityId;
use living_world_domain::roamer::RoamerId;
use living_world_protocol::ErrorCode;
use living_world_rules::encounter::{self, LockError};

use super::change::Rejection;
use crate::world::types::WorldState;

/// 조우 상대 개체(`contact`)를 `battle` 이 잠근다. 잠긴 개체는 `participants`(전투를 치르는 캐릭터들)만 가까이 갈 수 있다.
/// 개체에서 온 조우가 아니면(매복·던전) 잠글 것이 없다.
pub(super) fn lock_contact(
    state: &mut WorldState,
    battle: u64,
    participants: &[EntityId],
) -> Result<(), LockError> {
    let Some(roamer) = state.contact else {
        return Ok(());
    };
    encounter::acquire(&mut state.locks, roamer, battle, participants)
}

/// 전투가 끝났다: 그 전투의 잠금을 푼다.
pub(super) fn release(state: &mut WorldState, battle: u64) {
    encounter::release_battle(&mut state.locks, battle);
}

/// 이 캐릭터가 `roamer` 에 다가가거나 싸울 수 있는가 (다른 전투가 잠갔으면 `ENCOUNTER_LOCKED`).
pub(super) fn guard(state: &WorldState, roamer: RoamerId) -> Result<(), Rejection> {
    encounter::check_access(&state.locks, roamer, state.character.id)
        .map_err(|error| Rejection::new(ErrorCode::EncounterLocked, error.to_string()))
}

/// 이 캐릭터에게 `roamer` 가 "조우 중" 인가.
pub(super) fn engaged(state: &WorldState, roamer: RoamerId) -> bool {
    state.locks.is_engaged_for(roamer, state.character.id)
}
