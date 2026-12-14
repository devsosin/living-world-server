//! 정착지 상점 정의 (design/23, D-032): 정적 가격표와 무한 재고.

use serde::{Deserialize, Serialize};

use crate::ids::{ItemId, LocationId};

/// 재고 한 줄: 아이템과 고정 가격.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopEntry {
    pub item: ItemId,
    pub price: u32,
}

/// 정착지 하나의 상점. 재고는 무한이고 가격은 세력·안정도의 영향을 받지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub location: LocationId,
    pub stock: Vec<ShopEntry>,
}

impl Shop {
    /// 재고에서 아이템의 개당 가격.
    pub fn price_of(&self, item: &ItemId) -> Option<u32> {
        self.stock
            .iter()
            .find(|entry| &entry.item == item)
            .map(|entry| entry.price)
    }
}
