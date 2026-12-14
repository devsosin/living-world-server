//! 정착지 상점 거래 규칙 (design/23, D-032·D-036): 구매·판매·재료 일괄 판매. 순수 계산이다.
//! 상태(`Character`)는 인자로 받고 새 값을 돌려주며, 거절되면 입력은 그대로다.

mod deal;
mod errors;
mod price;

pub use deal::{Settlement, buy, sell, sell_bulk};
pub use errors::TradeError;
pub use price::{
    SELL_PERCENT_BASE, SELL_PERCENT_MAX, SELL_PERCENT_PER_HAGGLING, sell_percent, sell_price,
};

#[cfg(test)]
mod tests;
