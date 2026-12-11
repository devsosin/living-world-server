//! 이벤트 종류 목록.

use serde::{Deserialize, Serialize};

use super::payload::EventBody;

/// 이벤트 `kind`. 전투 시작·종료·프레임·테이밍 결과는 server#17 에서 더한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    MoveStarted,
    MoveCompleted,
    MoveCancelled,
    EncounterStarted,
    UnitEnlisted,
    StateChanged,
}

impl EventBody {
    /// 이 본문의 `kind`.
    pub fn kind(&self) -> EventKind {
        match self {
            EventBody::MoveStarted { .. } => EventKind::MoveStarted,
            EventBody::MoveCompleted { .. } => EventKind::MoveCompleted,
            EventBody::MoveCancelled { .. } => EventKind::MoveCancelled,
            EventBody::EncounterStarted { .. } => EventKind::EncounterStarted,
            EventBody::UnitEnlisted { .. } => EventKind::UnitEnlisted,
            EventBody::StateChanged { .. } => EventKind::StateChanged,
        }
    }
}
