//! 선로 위 메시지 모양: 서버 → 클라이언트 프레임 인코딩과 클라이언트 → 서버 메시지 해석.

use living_world_protocol::{
    BattleMessage, ChatPush, EventSeq, NearbyMessage, SessionMessage, Snapshot, WorldEvent,
};
use serde::{Deserialize, Serialize};

/// 클라이언트 → 서버. 지금은 `resume` 하나다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// 마지막으로 처리한 `seq`. 그 뒤 이벤트를 다시 받는다.
    Resume { resume_from: EventSeq },
}

impl ClientMessage {
    /// 텍스트 프레임을 읽는다. 모르는 메시지는 `None`.
    pub fn parse(text: &str) -> Option<ClientMessage> {
        serde_json::from_str(text).ok()
    }
}

/// 서버 → 클라이언트 `{"kind":"snapshot","payload":…}`.
#[derive(Debug, Serialize)]
struct SnapshotFrame<'a> {
    kind: &'static str,
    payload: &'a Snapshot,
}

/// `{seq, kind, payload, state_version, text}`.
pub fn encode_event(event: &WorldEvent) -> Option<String> {
    serde_json::to_string(event).ok()
}

/// `nearby_updated` (`seq`·`state_version` 없음).
pub fn encode_nearby(message: &NearbyMessage) -> Option<String> {
    serde_json::to_string(message).ok()
}

/// `chat_message` (`seq`·`state_version` 없음).
pub fn encode_chat(message: &ChatPush) -> Option<String> {
    serde_json::to_string(message).ok()
}

/// `session_replaced` (`seq`·`state_version` 없음).
pub fn encode_session(message: &SessionMessage) -> Option<String> {
    serde_json::to_string(message).ok()
}

/// 재전송 대신 보내는 현재 상태.
pub fn encode_snapshot(snapshot: &Snapshot) -> Option<String> {
    serde_json::to_string(&SnapshotFrame {
        kind: "snapshot",
        payload: snapshot,
    })
    .ok()
}

/// `battle_frame` / `battle_snapshot` (`seq`·`state_version` 없음).
pub fn encode_battle(message: &BattleMessage) -> Option<String> {
    serde_json::to_string(message).ok()
}

#[cfg(test)]
mod tests;
