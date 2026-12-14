use serde_json::json;

use super::*;

#[test]
fn sell_rate_defaults_to_forty_percent() {
    let shop: ShopView = serde_json::from_value(json!({ "shop_id": "s", "stock": [] })).unwrap();
    assert_eq!(shop.sell_rate, SHOP_SELL_RATE_DEFAULT);
    assert_eq!(shop.sell_rate, 0.40);
}

#[test]
fn trade_kind_and_filter_names() {
    assert_eq!(
        serde_json::to_value(TradeKind::SellBulk).unwrap(),
        json!("sell_bulk")
    );
    assert_eq!(
        serde_json::to_value(BulkFilter::Materials).unwrap(),
        json!("materials")
    );
}
