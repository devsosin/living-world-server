//! 구매·판매·일괄 판매.

use living_world_domain::character::Character;
use living_world_domain::ids::ItemId;
use living_world_domain::item::{Item, ItemKind, Shop};

use super::errors::TradeError;
use super::price::sell_price;

/// 거래 결과: 새 캐릭터와 금화 변화(구매는 음수).
#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    pub character: Character,
    pub gold_change: i64,
}

/// `count` 개를 산다. 금화 → 가방 순으로 검사하고 둘 다 되어야만 반영한다.
///
/// # Errors
/// 수량 0, 재고에 없음, 금화 부족, 가방 부족.
pub fn buy(
    character: &Character,
    items: &[Item],
    shop: &Shop,
    item: &ItemId,
    count: u32,
) -> Result<Settlement, TradeError> {
    if count == 0 {
        return Err(TradeError::ZeroCount);
    }
    let price = shop
        .price_of(item)
        .ok_or_else(|| TradeError::NotInStock(item.clone()))?;
    let def = items
        .iter()
        .find(|def| &def.id == item)
        .ok_or_else(|| TradeError::NotInStock(item.clone()))?;
    let total = u64::from(price) * u64::from(count);
    if total > u64::from(character.gold) {
        return Err(TradeError::NotEnoughGold {
            needed: total,
            have: character.gold,
        });
    }
    let mut next = character.clone();
    next.inventory
        .try_add(def, count)
        .map_err(|_| TradeError::BagFull)?;
    next.gold -= u32::try_from(total).map_err(|_| TradeError::GoldOverflow)?;
    Ok(Settlement {
        character: next,
        gold_change: -i64::try_from(total).map_err(|_| TradeError::GoldOverflow)?,
    })
}

/// 가방의 `count` 개를 `percent`% 로 판다. 착용 중이면 거절한다.
///
/// # Errors
/// 수량 0, 정의에 없음, 가방에 부족(착용 중이면 `Equipped`), 금화 상한.
pub fn sell(
    character: &Character,
    items: &[Item],
    item: &ItemId,
    count: u32,
    percent: u32,
) -> Result<Settlement, TradeError> {
    if count == 0 {
        return Err(TradeError::ZeroCount);
    }
    let def = items
        .iter()
        .find(|def| &def.id == item)
        .ok_or_else(|| TradeError::NotInBag(item.clone()))?;
    let mut next = character.clone();
    if next.inventory.remove(item, count).is_err() {
        let worn = character.equipment.worn().any(|id| id == item);
        return Err(if worn && character.inventory.count(item) == 0 {
            TradeError::Equipped(item.clone())
        } else {
            TradeError::NotInBag(item.clone())
        });
    }
    let gained = sell_price(def.value, count, percent);
    credit(next, gained)
}

/// 가방의 재료를 전부 판다 (착용 장비·소모품은 건드리지 않는다).
///
/// # Errors
/// 팔 재료 없음, 금화 상한.
pub fn sell_bulk(
    character: &Character,
    items: &[Item],
    percent: u32,
) -> Result<Settlement, TradeError> {
    let mut next = character.clone();
    let mut gained = 0u64;
    for def in items.iter().filter(|def| def.kind == ItemKind::Material) {
        let count = character.inventory.count(&def.id);
        if count > 0 {
            next.inventory
                .remove(&def.id, count)
                .map_err(|_| TradeError::NotInBag(def.id.clone()))?;
            gained += sell_price(def.value, count, percent);
        }
    }
    if next.inventory == character.inventory {
        return Err(TradeError::NothingToSell);
    }
    credit(next, gained)
}

fn credit(mut next: Character, gained: u64) -> Result<Settlement, TradeError> {
    let gold = u64::from(next.gold) + gained;
    next.gold = u32::try_from(gold).map_err(|_| TradeError::GoldOverflow)?;
    Ok(Settlement {
        character: next,
        gold_change: i64::try_from(gained).map_err(|_| TradeError::GoldOverflow)?,
    })
}
