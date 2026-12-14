//! 버리기 (design/20): 가방의 아이템을 영구히 없앤다.

use living_world_domain::character::Character;
use living_world_domain::ids::ItemId;

use super::errors::{ItemCommandError, Situation};

/// 가방에서 `count` 개를 버린 새 캐릭터. 모자라거나 0 개면 거절한다.
///
/// # Errors
/// 전투 중, 가방에 그만큼 없음.
pub fn discard(
    character: &Character,
    item: &ItemId,
    count: u32,
    situation: Situation,
) -> Result<Character, ItemCommandError> {
    situation.ensure_free()?;
    let mut next = character.clone();
    next.inventory
        .remove(item, count)
        .map_err(|_| ItemCommandError::NotInBag(item.clone()))?;
    Ok(next)
}
