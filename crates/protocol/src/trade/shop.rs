//! 정착지 상점 (D-032·D-036).

use living_world_domain::ids::ItemId;
use serde::{Deserialize, Serialize};

use crate::ids::ShopId;

/// 매입 비율 기본값 (플레이어가 팔 때 기준가의 40%). 상인의 흥정 숙련이 올린다(최대 0.50).
pub const SHOP_SELL_RATE_DEFAULT: f64 = 0.40;

/// 재고 한 줄: 무한 재고, 고정 가격.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopStock {
    pub item: ItemId,
    pub price: u32,
}

/// 스냅샷 `shop`: 상점이 있는 정착지에 정지해 있을 때만.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShopView {
    pub shop_id: ShopId,
    pub stock: Vec<ShopStock>,
    /// 매입 비율. 생략하면 0.40.
    #[serde(default = "default_sell_rate")]
    pub sell_rate: f64,
}

/// `sell_bulk.filter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulkFilter {
    Materials,
}

/// `shop_traded.kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeKind {
    Buy,
    Sell,
    SellBulk,
}

fn default_sell_rate() -> f64 {
    SHOP_SELL_RATE_DEFAULT
}
