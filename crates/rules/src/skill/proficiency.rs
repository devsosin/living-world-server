//! 무기 계열 숙련 (D-038). 카운터·효과 계산은 단련(`crate::passive`)의 한 종류로 흡수됐고, 여기는 기존 이름을 잇는다.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{
    Character, MASTERY_THRESHOLDS, ProficiencyBonus, level_for_counter,
};
use living_world_domain::item::{Item, WeaponType};

use crate::passive::passive_bonus;

pub use crate::passive::PROFICIENCY_PERCENT_PER_LEVEL;
pub use crate::passive::record_weapon_hits;

/// 장착한 무기 계열의 숙련·단련 보정. 무기가 없으면 걷기·맷집 보정만 있다.
pub fn proficiency_bonus(character: &Character, weapon: Option<WeaponType>) -> ProficiencyBonus {
    passive_bonus(character, weapon)
}

/// 장비·무기 숙련·단련을 모두 반영한 능력치 (`rules::battle` 입력, 스킬 요건 평가 기준).
pub fn effective_stats(character: &Character, catalog: &[Item]) -> Attributes {
    let weapon = character
        .equipment
        .weapon
        .as_ref()
        .and_then(|id| catalog.iter().find(|item| &item.id == id))
        .and_then(|item| item.weapon_type);
    character.effective_stats(catalog, proficiency_bonus(character, weapon))
}

/// 스킬 계열(`scales_as`)의 공격 식으로 계산한 공격값. 장착 무기가 그 계열이면 평소 공격력 그대로다.
/// 아니면(주문을 다른 무기로 쓸 때) 그 무기의 숙련·단련 보정과 그 무기 자체의 장비 가산 없이 지능 같은 주 스탯 식만 쓴다.
pub fn skill_family_attack(character: &Character, catalog: &[Item], family: WeaponType) -> u32 {
    let weapon = character.weapon_type(catalog);
    if weapon == Some(family) {
        return character
            .effective_stats(catalog, proficiency_bonus(character, weapon))
            .attack;
    }
    let mut unarmed = character.clone();
    unarmed.equipment.weapon = None;
    unarmed
        .effective_stats_as(catalog, proficiency_bonus(&unarmed, None), Some(family))
        .attack
}

/// 무기 숙련의 다음 단계까지 진행(0~1, 최고 단계는 1). 스킬과 달리 정확한 값이 화면에 보인다 (D-038).
pub fn proficiency_progress(counter: u32) -> f64 {
    let level = level_for_counter(counter) as usize;
    let Some(&upper) = MASTERY_THRESHOLDS.get(level - 1) else {
        return 1.0;
    };
    let lower = if level == 1 {
        0
    } else {
        MASTERY_THRESHOLDS[level - 2]
    };
    f64::from(counter - lower) / f64::from(upper - lower)
}
