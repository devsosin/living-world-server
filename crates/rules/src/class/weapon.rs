//! 시작 무기 선택 (D-029 정정): 직업을 정하지 않고 무기를 쥐어 그 계열 숙련 1 로 시작한다.

use living_world_domain::character::{Character, WeaponProficiency};
use living_world_domain::ids::ItemId;
use living_world_domain::item::{Item, WeaponType};
use thiserror::Error;

/// 시작 무기 4종 (낡은 검·견습 지팡이·단검·사냥 활).
pub const STARTING_WEAPONS: [&str; 4] = ["worn_sword", "apprentice_staff", "dagger", "hunting_bow"];

/// 거절 사유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StartingWeaponError {
    /// 이미 골랐다 (`STARTING_WEAPON_ALREADY_CHOSEN`).
    #[error("시작 무기를 이미 골랐다")]
    AlreadyChosen,
    /// 시작 무기가 아니다 (`ITEM_NOT_FOUND`).
    #[error("시작 무기가 아니다")]
    NotAStartingWeapon,
    /// 끼고 있던 무기를 가방에 돌려놓을 칸이 없다 (`BAG_FULL`).
    #[error("가방에 빈 칸이 없다")]
    BagFull,
}

/// 카탈로그의 시작 무기 후보 `(아이템, 계열)`.
pub fn starting_weapons(catalog: &[Item]) -> Vec<(ItemId, WeaponType)> {
    STARTING_WEAPONS
        .iter()
        .filter_map(|id| catalog.iter().find(|item| item.id.0 == *id))
        .filter_map(|item| Some((item.id.clone(), item.weapon_type?)))
        .collect()
}

/// 시작 무기를 쥔다 (착용 상태로 시작). 끼고 있던 무기는 가방으로 돌아가고, 계열 숙련이 1단계로 생긴다.
///
/// # Errors
/// 이미 골랐거나, 시작 무기가 아니거나, 가방이 가득 찼다.
pub fn choose_starting_weapon(
    character: &Character,
    catalog: &[Item],
    weapon: &ItemId,
) -> Result<Character, StartingWeaponError> {
    if character.starting_weapon_chosen {
        return Err(StartingWeaponError::AlreadyChosen);
    }
    let (_, weapon_type) = starting_weapons(catalog)
        .into_iter()
        .find(|(id, _)| id == weapon)
        .ok_or(StartingWeaponError::NotAStartingWeapon)?;
    let mut next = character.clone();
    if let Some(old) = next.equipment.weapon.take()
        && let Some(def) = catalog.iter().find(|item| item.id == old)
    {
        next.inventory
            .try_add(def, 1)
            .map_err(|_| StartingWeaponError::BagFull)?;
    }
    next.equipment.weapon = Some(weapon.clone());
    if !next
        .weapon_proficiency
        .iter()
        .any(|entry| entry.weapon_type == weapon_type)
    {
        next.weapon_proficiency.push(WeaponProficiency {
            weapon_type,
            counter: 0,
        });
    }
    next.starting_weapon_chosen = true;
    Ok(next)
}
