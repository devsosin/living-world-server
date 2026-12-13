//! 세력 자원 오류.

use thiserror::Error;

/// 자원 변경·검증 실패.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FactionError {
    #[error("식량이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughFood { need: u32, have: u32 },
    #[error("병력이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughTroops { need: u32, have: u32 },
    #[error("병력 {troops} 이 상한 {cap} 을 넘는다")]
    TroopsOverCap { troops: u32, cap: u32 },
}
