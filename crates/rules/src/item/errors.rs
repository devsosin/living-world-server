//! 착용·해제·사용 공통 오류.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{EquipSlot, ItemSlot};
use thiserror::Error;

/// 규칙을 적용하는 상황. 전투 중에는 장비·소모품을 바꿀 수 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situation {
    Free,
    InBattle,
}

impl Situation {
    pub(super) fn ensure_free(self) -> Result<(), ItemCommandError> {
        match self {
            Situation::Free => Ok(()),
            Situation::InBattle => Err(ItemCommandError::InBattle),
        }
    }
}

/// 거절 사유. 괄호는 계약의 오류 코드 (design/15)이고 거절되면 상태는 바뀌지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ItemCommandError {
    /// 전투 중에는 불가 (`INVALID_ACTION`).
    #[error("전투 중에는 할 수 없다")]
    InBattle,
    /// 정의에 없는 아이템 (`ITEM_NOT_FOUND`).
    #[error("정의에 없는 아이템: {0:?}")]
    UnknownItem(ItemId),
    /// 가방에 없다 (`ITEM_NOT_FOUND`).
    #[error("가방에 없는 아이템: {0:?}")]
    NotInBag(ItemId),
    /// 장비가 아니다 (`INVALID_ACTION`).
    #[error("장비가 아닌 아이템: {0:?}")]
    NotEquipment(ItemId),
    /// 쓸 수 없는 아이템 (`INVALID_ACTION`).
    #[error("쓸 수 없는 아이템: {0:?}")]
    NotUsable(ItemId),
    /// 회복할 것이 없어 쓸 이유가 없다 (`INVALID_ACTION`).
    #[error("효과가 없다: {0:?}")]
    NoEffect(ItemId),
    /// 레벨 미달 (`LEVEL_TOO_LOW`).
    #[error("레벨 {required} 이상이어야 한다 (현재 {level})")]
    LevelTooLow { required: u32, level: u32 },
    /// 칸이 맞지 않는다 (`SLOT_MISMATCH`).
    #[error("{item:?} 장비는 {requested:?} 칸에 끼울 수 없다")]
    SlotMismatch {
        item: ItemSlot,
        requested: EquipSlot,
    },
    /// 벗을 장비가 없다 (`INVALID_ACTION`).
    #[error("{0:?} 칸이 비어 있다")]
    NothingEquipped(EquipSlot),
    /// 가방에 빈 칸이 없다 (`BAG_FULL`).
    #[error("가방에 빈 칸이 없다")]
    BagFull,
}
