//! 최근 이벤트 조회: 플레이 로그 복원용 읽기 전용 쪽 읽기.

use living_world_protocol::{EventsPage, EventsQuery};

use crate::world::constants::{EVENTS_DEFAULT_LIMIT, EVENTS_MAX_LIMIT};
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;

/// 최신순 이벤트 한 쪽. 만기 작업을 정산하지 않고 상태·시계·작업 큐를 건드리지 않는다.
/// `limit` 은 1~200 으로 맞춘다 (없으면 50).
pub(in crate::world) async fn recent_events(
    store: &WorldStore,
    query: EventsQuery,
) -> Result<EventsPage, WorldError> {
    let limit = query
        .limit
        .map_or(EVENTS_DEFAULT_LIMIT, |limit| limit as usize)
        .clamp(1, EVENTS_MAX_LIMIT);
    store
        .run(move |state| {
            let (events, next_before_seq) = state.events.page(query.before_seq, limit);
            EventsPage {
                events,
                next_before_seq,
                state_version: state.state_version,
            }
        })
        .await
}
