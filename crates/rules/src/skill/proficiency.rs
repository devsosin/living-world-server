//! 무기 계열 숙련 (D-038).

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{
    Character, MASTERY_THRESHOLDS, ProficiencyBonus, WeaponProficiency, level_for_counter,
};
use living_world_domain::item::{Item, WeaponType};

/// 숙련 단계당 공격·명중 보정 퍼센트 (가설, 버림은 `ProficiencyBonus::apply`).
pub const PROFICIENCY_PERCENT_PER_LEVEL: u32 = 3;

/// 해당 계열 무기로 적중한 횟수를 쌓고, 단계가 올랐으면 새 단계를 돌려준다.
/// 계열을 처음 쓰면 숙련 1 이 생긴다(그 적중은 이미 센다).
pub fn record_weapon_hits(character: &mut Character, weapon: WeaponType, hits: u32) -> Option<u32> {
    let index = match character
        .weapon_proficiency
        .iter()
        .position(|p| p.weapon_type == weapon)
    {
        Some(index) => index,
        None => {
            character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: weapon,
                counter: 0,
            });
            character.weapon_proficiency.len() - 1
        }
    };
    let entry = &mut character.weapon_proficiency[index];
    let before = entry.level();
    entry.counter = entry.counter.saturating_add(hits);
    let after = entry.level();
    (after > before).then_some(after)
}

/// 장착한 무기 계열의 숙련 보정. 무기가 없거나 계열이 없으면 보정 없음.
pub fn proficiency_bonus(character: &Character, weapon: Option<WeaponType>) -> ProficiencyBonus {
    let level = weapon
        .and_then(|w| {
            character
                .weapon_proficiency
                .iter()
                .find(|p| p.weapon_type == w)
        })
        .map_or(0, WeaponProficiency::level);
    let percent = level * PROFICIENCY_PERCENT_PER_LEVEL;
    ProficiencyBonus {
        attack_percent: percent,
        accuracy_percent: percent,
    }
}

/// 장비·무기 숙련을 모두 반영한 능력치 (`rules::battle` 입력, 스킬 요건 평가 기준).
pub fn effective_stats(character: &Character, catalog: &[Item]) -> Attributes {
    let weapon = character
        .equipment
        .weapon
        .as_ref()
        .and_then(|id| catalog.iter().find(|item| &item.id == id))
        .and_then(|item| item.weapon_type);
    character.effective_stats(catalog, proficiency_bonus(character, weapon))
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
