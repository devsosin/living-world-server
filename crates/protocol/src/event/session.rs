//! 연결 수명 메시지: 월드 이벤트가 아니다.

use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;

/// WebSocket 메시지 `{"kind": "session_replaced", "payload": {"code": "SESSION_REPLACED"}}` (D-183).
/// 같은 캐릭터로 새 연결이 열려 이 연결을 닫는다는 알림이다 (마지막 연결 우선). `seq`·`state_version` 이 없고
/// 재전송 대상이 아니다. 클라이언트는 이 알림 뒤 자동으로 다시 붙지 않는다 (두 기기가 서로 밀어내지 않게).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum SessionMessage {
    SessionReplaced { code: ErrorCode },
}

impl SessionMessage {
    /// 연결이 새 연결에 밀려났다는 알림.
    pub fn replaced() -> SessionMessage {
        SessionMessage::SessionReplaced {
            code: ErrorCode::SessionReplaced,
        }
    }
}
