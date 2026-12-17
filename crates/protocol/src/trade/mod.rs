//! 상점·주점 계약 (design/15 "PHASE 2 계약 초안", design/23·24).

mod shop;
mod tavern;

pub use shop::{BulkFilter, SHOP_SELL_RATE_DEFAULT, ShopStock, ShopView, TradeKind};
pub use tavern::{MercenaryCandidate, RarityOdds, RecruitBlock, TavernView};

#[cfg(test)]
mod tests;
