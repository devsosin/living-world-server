//! 정착지 상점: 구매·판매·일괄 판매, 오류 코드, 멱등, 거래감 발견, 스냅샷 `shop`.

use living_world_domain::ids::{ItemId, LocationId, SkillId};
use living_world_domain::time::Position;
use living_world_protocol::{
    ActionId, ActionRequest, BattleId, BulkFilter, ErrorCode, EventBody, EventSeq, TradeKind,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

fn buy_req(item: &str, count: u32, key: &str) -> ActionRequest {
    let mut req = request(ActionId::BuyItem, Some(item), 0, key);
    req.count = Some(count);
    req
}

fn sell_req(item: &str, count: u32, key: &str) -> ActionRequest {
    let mut req = request(ActionId::SellItem, Some(item), 0, key);
    req.count = Some(count);
    req
}

async fn gold(fx: &Fixture) -> u32 {
    fx.store.run(|state| state.character.gold).await.unwrap()
}

async fn give(fx: &Fixture, raw: &'static str, count: u32) {
    fx.store
        .run(move |state| {
            let def = state
                .catalog
                .items
                .iter()
                .find(|def| def.id.0 == raw)
                .unwrap()
                .clone();
            state.character.inventory.try_add(&def, count).unwrap();
        })
        .await
        .unwrap();
}

async fn trades(fx: &Fixture) -> Vec<(TradeKind, i64)> {
    fx.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .into_iter()
                .filter_map(|event| match event.body {
                    EventBody::ShopTraded {
                        kind, gold_change, ..
                    } => Some((kind, gold_change)),
                    _ => None,
                })
                .collect()
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn buying_and_selling_move_gold_and_items_with_one_event_each() {
    let fx = fixture();
    let start = gold(&fx).await;
    act(&fx, buy_req("health_potion", 2, "b1")).await.unwrap();
    assert_eq!(gold(&fx).await, start - 60);
    give(&fx, "bone", 5).await;
    act(&fx, sell_req("bone", 5, "s1")).await.unwrap(); // 5 × 5 × 40% = 10
    assert_eq!(gold(&fx).await, start - 50);
    give(&fx, "wolf_pelt", 3).await; // 8 × 3 × 40% = 9
    let mut bulk = request(ActionId::SellBulk, None, 0, "s2");
    bulk.filter = Some(BulkFilter::Materials);
    act(&fx, bulk).await.unwrap();
    assert_eq!(gold(&fx).await, start - 41);
    assert_eq!(
        trades(&fx).await,
        [
            (TradeKind::Buy, -60),
            (TradeKind::Sell, 10),
            (TradeKind::SellBulk, 9)
        ]
    );
}

#[tokio::test]
async fn rejections_use_the_contract_codes_and_change_nothing() {
    let fx = fixture();
    let start = gold(&fx).await;
    assert_eq!(
        code(act(&fx, buy_req("health_potion", 1_000, "b1")).await),
        ErrorCode::NotEnoughGold
    );
    assert_eq!(
        code(act(&fx, buy_req("chieftain_greatsword", 1, "b2")).await),
        ErrorCode::ItemNotFound
    );
    assert_eq!(
        code(act(&fx, sell_req("iron_ore", 1, "s1")).await),
        ErrorCode::ItemNotFound
    );
    // 착용 중인 장비는 팔 수 없다.
    fx.store
        .run(|state| state.character.equipment.weapon = Some(ItemId::new("worn_sword")))
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, sell_req("worn_sword", 1, "s2")).await),
        ErrorCode::InvalidAction
    );
    // 가방이 가득 차면 구매는 거절한다 (전리품 보류로 보내지 않는다).
    fx.store
        .run(|state| {
            state.character.inventory.capacity =
                u32::try_from(state.character.inventory.used_slots()).unwrap();
        })
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, buy_req("mana_potion", 1, "b3")).await),
        ErrorCode::BagFull
    );
    assert_eq!(gold(&fx).await, start);
    assert!(trades(&fx).await.is_empty());
}

#[tokio::test]
async fn trading_is_only_possible_standing_at_a_shop_and_not_in_battle() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("north_forest"),
            };
        })
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, buy_req("health_potion", 1, "b1")).await),
        ErrorCode::NotAtShop
    );
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.shop.is_none());
    assert!(!snap.available_actions.contains(&ActionId::BuyItem));

    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("gate"),
            };
            state.battle = Some(BattleId(1));
        })
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, buy_req("health_potion", 1, "b2")).await),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn a_replayed_request_is_charged_once() {
    let fx = fixture();
    let start = gold(&fx).await;
    let mut req = buy_req("health_potion", 1, "same");
    req.expected_state_version = fx.version().await;
    fx.act(req.clone()).await.unwrap();
    fx.act(req).await.unwrap();
    assert_eq!(gold(&fx).await, start - 30);
    assert_eq!(trades(&fx).await.len(), 1);
}

#[tokio::test]
async fn the_snapshot_shows_the_shop_and_the_trade_actions() {
    let fx = fixture();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let shop = snap.shop.unwrap();
    assert_eq!(shop.shop_id.0, "gate_shop");
    assert!((shop.sell_rate - 0.40).abs() < 1e-9);
    assert!(
        shop.stock
            .iter()
            .any(|s| s.item == id("health_potion") && s.price == 30)
    );
    assert!(snap.available_actions.contains(&ActionId::BuyItem));
    assert!(snap.available_actions.contains(&ActionId::SellItem));
    assert!(!snap.available_actions.contains(&ActionId::SellBulk));
    give(&fx, "bone", 1).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.available_actions.contains(&ActionId::SellBulk));
}

#[tokio::test]
async fn ten_distinct_trades_discover_trade_sense_but_repeats_do_not_count() {
    let fx = fixture();
    let sense = SkillId::new("trade_sense");
    let known = |fx: &Fixture| {
        let sense = sense.clone();
        let store = fx.store.clone();
        async move {
            store
                .run(move |state| state.character.has_skill(&sense))
                .await
                .unwrap()
        }
    };
    fx.store
        .run(|state| state.character.gold = 100_000)
        .await
        .unwrap();
    // 같은 거래만 되풀이하면 처음 한 번만 센다.
    for n in 0..15 {
        act(&fx, buy_req("health_potion", 1, &format!("rep{n}")))
            .await
            .unwrap();
    }
    assert!(!known(&fx).await);
    // 서로 다른 거래를 번갈아 하면 쌓인다.
    let items = ["mana_potion", "food_pack", "worn_sword", "dagger"];
    for n in 0..10 {
        act(&fx, buy_req(items[n % items.len()], 1, &format!("var{n}")))
            .await
            .unwrap();
    }
    assert!(known(&fx).await);
}
