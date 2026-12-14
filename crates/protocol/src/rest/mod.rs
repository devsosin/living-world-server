//! 휴식 계약 (SRV-61, D-020): 스냅샷 `rest`, `rest_started`·`rest_ended` 이벤트의 값 타입.
//!
//! 모든 새 필드는 선택이라 옛 클라이언트가 그대로 읽는다 (`PROTOCOL_VERSION` 유지).

use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

pub use living_world_rules::recovery::RestPlace;

/// 휴식이 끝난 까닭 (`rest_ended.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestEndReason {
    /// HP·MP 가 가득 차서 끝났다.
    Completed,
    /// 이동을 시작해 끊겼다.
    Moved,
    /// 전투가 시작돼 끊겼다.
    Battle,
}

/// 스냅샷 `rest`: 쉬는 중일 때만 있다. `character.hp`·`mp` 는 지금까지 회복한 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestView {
    pub place: RestPlace,
    pub started_at_seconds: GameTime,
    /// HP·MP 가 둘 다 가득 차는 예상 게임 시각 (이동·전투로 끊기지 않는 한).
    pub full_at_seconds: GameTime,
}

#[cfg(test)]
mod tests;
