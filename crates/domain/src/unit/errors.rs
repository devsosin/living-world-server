//! 부대 오류.

use thiserror::Error;

use super::constants::ARMY_SLOT_LIMIT;
use super::types::Unit;
use crate::EntityId;

/// 부대 편입·검증 실패.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArmyError {
    /// 슬롯이 가득 찼다. 유닛(포획 개체)을 돌려줘 ID 를 잃지 않게 한다 (DOC-2).
    #[error("부대 슬롯이 가득 찼다 (상한 {ARMY_SLOT_LIMIT})")]
    Full(Box<Unit>),
    #[error("유닛 ID 중복: {0:?}")]
    DuplicateUnit(EntityId),
}
