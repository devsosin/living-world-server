//! 전투 뒤 멈춘 이동 계약 (SRV-62): 스냅샷 `paused_move`, `move_paused` 이벤트의 값 타입.
//!
//! 모든 새 필드는 선택이라 옛 클라이언트가 그대로 읽는다 (`PROTOCOL_VERSION` 유지).

use living_world_domain::ids::LocationId;
use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use crate::path::MoveMode;

pub use living_world_rules::movement::PauseReason;

/// 스냅샷 `paused_move`: 전투 뒤 멈춰 선택을 기다리는 이동. 선택지는 `resume_move`(이어 가기)와 `rest`(휴식),
/// 그 밖의 이동 명령(다른 곳으로)이다. 이동이 끝나거나 새 이동을 시작하면 사라진다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PausedMove {
    pub reason: PauseReason,
    /// 목적지가 장소일 때 그 장소.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<LocationId>,
    pub target: MapPoint,
    pub mode: MoveMode,
}

#[cfg(test)]
mod tests;
