//! 확정 이벤트 하나를 남기는 공통 길: `state_version` + 1 과 기록.

use living_world_domain::EntityId;
use living_world_protocol::{EventBody, StateVersion};

use super::chat;
use crate::world::types::WorldState;

/// 상태 변경 하나를 확정한다: 버전을 올리고 이벤트를 남긴다 (지금 활성인 캐릭터의 기록에).
pub(in crate::world) fn emit(state: &mut WorldState, text: String, body: EventBody) {
    state.state_version = StateVersion(state.state_version.0 + 1);
    state.append_event(text, body);
}

/// 월드 사건(세력 소식·사건·전쟁)을 월드의 모든 캐릭터의 기록에 남긴다. 캐릭터마다 자기 순번·버전으로 한 번씩이다.
/// 본문은 보는 캐릭터에 따라 달라질 수 있어(`my_contribution`) 캐릭터 번호로 만든다.
pub(in crate::world) fn emit_world(
    state: &mut WorldState,
    text: &str,
    body: impl Fn(EntityId) -> EventBody,
) {
    let mut copies = Vec::new();
    state.for_each_character(|state| {
        let body = body(state.character.id);
        emit(state, text.to_owned(), body);
        copies.push((state.character.id.0, state.events.last_seq()));
    });
    // AI 연출은 사건 하나에 한 번 오므로 모든 사본을 한 사건으로 묶어 둔다.
    state.event_copies.record(copies);
    // 세계 소식 채널에도 한 줄 남긴다 (서버가 만든 읽기 전용).
    chat::world_news(state, text);
}
