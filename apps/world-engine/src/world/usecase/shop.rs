//! 정착지 상점 (design/23): `buy_item`·`sell_item`·`sell_bulk`, 스냅샷 `shop`.
//! 거래는 이벤트 하나가 금화·가방 변경을 함께 확정한다 (이동 변경 경로를 거치지 않는다, `bag` 과 같다).
//! 같은 요청의 재전송은 `act` 의 멱등 키가 막는다.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{Item, ItemKind, Shop};
use living_world_domain::time::Position;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, BulkFilter, ErrorCode, EventBody, ShopId,
    ShopStock, ShopView, TradeKind,
};
use living_world_rules::skill::SkillEvent;
use living_world_rules::trade::{Settlement, TradeError, buy, sell, sell_bulk, sell_percent};

use super::change::Rejection;
use super::emit::emit;
use super::{loot, narration, recovery, skills, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::BuyItem | ActionId::SellItem | ActionId::SellBulk
    )
}

/// 거래 하나를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    // 정착지의 상점 앞에 정지해 있어야 한다. 전투 중은 `act` 가 이미 거절한다.
    let shop = shop_here(state)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::NotAtShop, "상점이 있는 정착지에 있지 않다"))?;
    recovery::commit(state, now.game_time);
    let count = request.count.unwrap_or(1);
    match request.action_id {
        ActionId::BuyItem => buy_item(state, &shop, &target(request)?, count),
        ActionId::SellItem => sell_item(state, &target(request)?, count),
        _ => sell_all(state, request.filter),
    }?;
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

fn buy_item(
    state: &mut WorldState,
    shop: &Shop,
    item: &ItemId,
    count: u32,
) -> Result<(), Rejection> {
    let done = buy(&state.character, &state.catalog.items, shop, item, count)
        .map_err(|error| trade_rejection(&error))?;
    let name = loot::item_name(state, item);
    let text = narration::item_bought(&name, count, done.gold_change.unsigned_abs());
    settle(
        state,
        done,
        text,
        TradeKind::Buy,
        Some((item.clone(), count)),
    );
    Ok(())
}

fn sell_item(state: &mut WorldState, item: &ItemId, count: u32) -> Result<(), Rejection> {
    let percent = sell_percent(&state.character);
    let done = sell(&state.character, &state.catalog.items, item, count, percent)
        .map_err(|error| trade_rejection(&error))?;
    let name = loot::item_name(state, item);
    let text = narration::item_sold(&name, count, done.gold_change.unsigned_abs());
    settle(
        state,
        done,
        text,
        TradeKind::Sell,
        Some((item.clone(), count)),
    );
    Ok(())
}

fn sell_all(state: &mut WorldState, filter: Option<BulkFilter>) -> Result<(), Rejection> {
    // 필터는 지금 `materials` 하나뿐이고 생략하면 그것으로 본다.
    let BulkFilter::Materials = filter.unwrap_or(BulkFilter::Materials);
    let percent = sell_percent(&state.character);
    let done = sell_bulk(&state.character, &state.catalog.items, percent)
        .map_err(|error| trade_rejection(&error))?;
    let text = narration::materials_sold(done.gold_change.unsigned_abs());
    settle(state, done, text, TradeKind::SellBulk, None);
    Ok(())
}

/// 거래를 확정한다: 캐릭터 교체, 이벤트 하나, 거래감 발견 평가.
fn settle(
    state: &mut WorldState,
    done: Settlement,
    text: String,
    kind: TradeKind,
    traded: Option<(ItemId, u32)>,
) {
    state.character = done.character;
    let key = format!(
        "{kind:?}:{}",
        traded.as_ref().map_or("", |(item, _)| item.0.as_str())
    );
    let distinct = state.last_trade.as_deref() != Some(key.as_str());
    state.last_trade = Some(key);
    emit(
        state,
        text,
        EventBody::ShopTraded {
            kind,
            item: traded.as_ref().map(|(item, _)| item.clone()),
            count: traded.map(|(_, count)| count),
            gold_change: done.gold_change,
        },
    );
    // 거래 누적은 스킬 `trade_sense` 의 발견 조건이다 (서버 비공개).
    skills::on_event(state, SkillEvent::Traded { distinct });
}

/// 지금 서 있는 정착지의 상점: 정지해 있을 때만 있다.
fn shop_here(state: &WorldState) -> Option<&Shop> {
    if state.travel.is_some() || state.character.dungeon_run.is_some() {
        return None;
    }
    let Position::AtNode { location } = &state.character.position else {
        return None;
    };
    state
        .catalog
        .shops
        .iter()
        .find(|shop| &shop.location == location)
}

/// 스냅샷 `shop`: 상점이 있는 정착지에 정지해 있을 때만.
pub(super) fn view(state: &WorldState) -> Option<ShopView> {
    let shop = shop_here(state)?;
    Some(ShopView {
        shop_id: ShopId::new(shop.id.clone()),
        stock: shop
            .stock
            .iter()
            .map(|entry| ShopStock {
                item: entry.item.clone(),
                price: entry.price,
            })
            .collect(),
        sell_rate: f64::from(sell_percent(&state.character)) / 100.0,
    })
}

/// 지금 요청할 수 있는 거래 행동.
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let mut ids = Vec::new();
    if shop_here(state).is_none() {
        return ids;
    }
    ids.push(ActionId::BuyItem);
    let bag = &state.character.inventory.stacks;
    if !bag.is_empty() {
        ids.push(ActionId::SellItem);
    }
    let has_material = |item: &Item| item.kind == ItemKind::Material;
    if bag
        .iter()
        .filter_map(|stack| state.catalog.items.iter().find(|def| def.id == stack.item))
        .any(has_material)
    {
        ids.push(ActionId::SellBulk);
    }
    ids
}

fn target(request: &ActionRequest) -> Result<ItemId, Rejection> {
    request
        .target_id
        .as_deref()
        .map(ItemId::new)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(아이템 ID)가 필요하다"))
}

/// 규칙 거절 → 계약 오류 코드 (design/15).
fn trade_rejection(error: &TradeError) -> Rejection {
    let code = match error {
        TradeError::NotInStock(_) | TradeError::NotInBag(_) => ErrorCode::ItemNotFound,
        TradeError::NotEnoughGold { .. } => ErrorCode::NotEnoughGold,
        TradeError::BagFull => ErrorCode::BagFull,
        TradeError::ZeroCount
        | TradeError::Equipped(_)
        | TradeError::NothingToSell
        | TradeError::GoldOverflow => ErrorCode::InvalidAction,
    };
    Rejection::new(code, error.to_string())
}
