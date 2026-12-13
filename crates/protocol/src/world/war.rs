//! 국경전 보고 값.

use living_world_domain::ids::FactionId;
use serde::{Deserialize, Serialize};

/// 단계 보고에서 한 편의 병력 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarSide {
    pub faction: FactionId,
    pub troops: u32,
    /// 사기 0~100.
    pub morale: u32,
    /// 이 전쟁에서 누적한 손실.
    pub losses: u32,
}

/// 전쟁 진행 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarStatus {
    Ongoing,
    Ended,
}

/// 전쟁 결과 (`status: ended` 일 때만).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarOutcome {
    DefenseHeld,
    Occupied,
    Truce,
}
