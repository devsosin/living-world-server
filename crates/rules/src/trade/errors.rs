//! 거래 거절 사유. 괄호는 계약의 오류 코드 (design/15)이고 거절되면 상태는 바뀌지 않는다.

use living_world_domain::ids::ItemId;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TradeError {
    /// 수량이 0 이다 (`INVALID_ACTION`).
    #[error("수량은 1 이상이어야 한다")]
    ZeroCount,
    /// 이 상점이 팔지 않는 아이템이다 (`ITEM_NOT_FOUND`).
    #[error("상점에 없는 아이템: {0:?}")]
    NotInStock(ItemId),
    /// 정의에 없거나 가방에 없다 (`ITEM_NOT_FOUND`).
    #[error("가방에 없는 아이템: {0:?}")]
    NotInBag(ItemId),
    /// 착용 중이라 팔 수 없다. 먼저 해제해야 한다 (`INVALID_ACTION`).
    #[error("착용 중인 장비는 팔 수 없다: {0:?}")]
    Equipped(ItemId),
    /// 팔 재료가 없다 (`INVALID_ACTION`).
    #[error("팔 재료가 없다")]
    NothingToSell,
    /// 금화가 모자란다 (`NOT_ENOUGH_GOLD`).
    #[error("금화가 모자란다: 필요 {needed}, 보유 {have}")]
    NotEnoughGold { needed: u64, have: u32 },
    /// 가방에 다 넣을 수 없다. 거래는 거절한다 (`BAG_FULL`).
    #[error("가방에 빈 칸이 없다")]
    BagFull,
    /// 금화가 `u32` 를 넘는다 (`INVALID_ACTION`).
    #[error("금화가 너무 많아진다")]
    GoldOverflow,
}
