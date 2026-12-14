//! 이벤트 종류 목록.

use serde::{Deserialize, Serialize};

use super::payload::EventBody;

/// 이벤트 `kind`. 전투 시작·종료는 확정 이벤트다. 프레임은 이벤트가 아니다 (`battle` 모듈).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    MoveStarted,
    MoveCompleted,
    MoveCancelled,
    MoveModeChanged,
    MovePaused,
    RestStarted,
    RestEnded,
    EncounterStarted,
    UnitEnlisted,
    StateChanged,
    BattleStarted,
    BattleEnded,
    WorldEventStarted,
    WorldEventUpdated,
    WorldEventResolved,
    TerritoryChanged,
    ChiefAction,
    WarReport,
    Narration,
    CatchUpCompleted,
}

impl EventBody {
    /// 이 본문의 `kind`.
    pub fn kind(&self) -> EventKind {
        match self {
            EventBody::MoveStarted { .. } => EventKind::MoveStarted,
            EventBody::MoveCompleted { .. } => EventKind::MoveCompleted,
            EventBody::MoveCancelled { .. } => EventKind::MoveCancelled,
            EventBody::MoveModeChanged { .. } => EventKind::MoveModeChanged,
            EventBody::MovePaused { .. } => EventKind::MovePaused,
            EventBody::RestStarted { .. } => EventKind::RestStarted,
            EventBody::RestEnded { .. } => EventKind::RestEnded,
            EventBody::EncounterStarted { .. } => EventKind::EncounterStarted,
            EventBody::UnitEnlisted { .. } => EventKind::UnitEnlisted,
            EventBody::StateChanged { .. } => EventKind::StateChanged,
            EventBody::BattleStarted(_) => EventKind::BattleStarted,
            EventBody::BattleEnded(_) => EventKind::BattleEnded,
            EventBody::WorldEventStarted { .. } => EventKind::WorldEventStarted,
            EventBody::WorldEventUpdated { .. } => EventKind::WorldEventUpdated,
            EventBody::WorldEventResolved { .. } => EventKind::WorldEventResolved,
            EventBody::TerritoryChanged { .. } => EventKind::TerritoryChanged,
            EventBody::ChiefAction { .. } => EventKind::ChiefAction,
            EventBody::WarReport { .. } => EventKind::WarReport,
            EventBody::Narration(_) => EventKind::Narration,
            EventBody::CatchUpCompleted(_) => EventKind::CatchUpCompleted,
        }
    }
}
