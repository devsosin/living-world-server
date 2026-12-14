//! 행동 검증 실패 이유.

use thiserror::Error;

/// Chief 행동을 확정할 수 없는 이유.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChiefError {
    #[error("식량이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughFood { need: u32, have: u32 },
    #[error("병력이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughTroops { need: u32, have: u32 },
    #[error("알 수 없는 세력: {0}")]
    UnknownTarget(String),
    #[error("자기 자신을 대상으로 할 수 없다")]
    SelfTarget,
    #[error("외교 상태가 맞지 않는다")]
    WrongDiplomacy,
    #[error("상대가 굶주린 약탈 세력이라 협상을 받지 않는다")]
    Refused,
    #[error("병력이 상한에 가깝다: 더 모집할 수 없다")]
    TroopsAtCap,
}
