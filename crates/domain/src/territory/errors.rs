//! 영토 오류.

use thiserror::Error;

/// 영토 변경·검증 실패.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TerritoryError {
    #[error("안정도 {0} 이 범위(0~100)를 벗어난다")]
    StabilityOutOfRange(u8),
    #[error("주둔 병력이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughGarrison { need: u32, have: u32 },
}
