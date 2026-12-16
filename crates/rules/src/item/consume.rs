//! 소모품 사용 (전투 밖에서만, design/20).

use living_world_domain::attributes::Attributes;
use living_world_domain::character::Character;
use living_world_domain::ids::ItemId;
use living_world_domain::item::Item;

use super::errors::{ItemCommandError, Situation};

/// 사용 결과: 새 캐릭터와 실제로 늘어난 양 (`item_used` 이벤트의 값).
#[derive(Debug, Clone, PartialEq)]
pub struct UseOutcome {
    pub character: Character,
    pub hp: u32,
    pub mp: u32,
    pub food: u32,
}

/// 소모품 하나를 쓴다. HP·MP 는 `effective`(장비 반영 능력치)의 최대치까지만 오른다.
/// 늘어나는 것이 하나도 없으면 아껴 두도록 `NoEffect` 로 거절한다.
///
/// # Errors
/// 전투 중, 정의·가방에 없음, 쓸 수 없는 아이템, 효과 없음.
pub fn use_item(
    character: &Character,
    catalog: &[Item],
    item: &ItemId,
    situation: Situation,
    effective: Attributes,
) -> Result<UseOutcome, ItemCommandError> {
    situation.ensure_free()?;
    let def = catalog
        .iter()
        .find(|def| &def.id == item)
        .ok_or_else(|| ItemCommandError::UnknownItem(item.clone()))?;
    let Some(effect) = def.effect.filter(|_| def.usable()) else {
        return Err(ItemCommandError::NotUsable(item.clone()));
    };
    if character.inventory.count(item) == 0 {
        return Err(ItemCommandError::NotInBag(item.clone()));
    }
    let hp = effect.hp.min(effective.max_hp.saturating_sub(character.hp));
    let mp = effect.mp.min(effective.max_mp.saturating_sub(character.mp));
    let food = effect.food;
    if hp == 0 && mp == 0 && food == 0 {
        return Err(ItemCommandError::NoEffect(item.clone()));
    }
    let mut next = character.clone();
    next.inventory
        .remove(item, 1)
        .map_err(|_| ItemCommandError::NotInBag(item.clone()))?;
    next.hp += hp;
    next.mp += mp;
    next.food = next.food.saturating_add(food);
    Ok(UseOutcome {
        character: next,
        hp,
        mp,
        food,
    })
}
