//! 세력 Chief 결정 소식 값 (`chief_action` 이벤트).

use serde::{Deserialize, Serialize};

/// Chief 가 확정한 행동의 종류. 아무것도 하지 않는 `wait` 는 소식이 되지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChiefActionKind {
    Scout,
    Attack,
    Supply,
    Negotiate,
}
