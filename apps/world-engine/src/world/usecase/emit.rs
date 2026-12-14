//! 확정 이벤트 하나를 남기는 공통 길: `state_version` + 1 과 기록.

use living_world_protocol::{EventBody, StateVersion};

use crate::world::types::WorldState;

/// 상태 변경 하나를 확정한다: 버전을 올리고 이벤트를 남긴다.
pub(in crate::world) fn emit(state: &mut WorldState, text: String, body: EventBody) {
    state.state_version = StateVersion(state.state_version.0 + 1);
    state.events.append(state.state_version, text, body);
}
