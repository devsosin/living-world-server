//! 단련 효과 계산: `(단계 − 1) × 계수`, 능력치별 합산 상한 (design/33 "단련").

use living_world_domain::character::{Character, PassiveKind, ProficiencyBonus, WeaponProficiency};
use living_world_domain::item::WeaponType;
use living_world_domain::stats::MAX_CRIT_BASIS_POINTS;

/// 무기 숙련 단계당 공격·명중 보정 퍼센트 (D-038, 가설).
pub const PROFICIENCY_PERCENT_PER_LEVEL: u32 = 3;

/// 최대 HP 퍼센트 합산 상한.
pub const MAX_HP_PERCENT_CAP: u32 = 10;
/// 공격·명중 퍼센트 합산 상한.
pub const ATTACK_ACCURACY_PERCENT_CAP: u32 = 15;
/// 방어 평면 합산 상한.
pub const DEFENSE_FLAT_CAP: u32 = 3;
/// 치명타 단련 보정 상한 (1/100 %p = +4%p).
pub const CRIT_BASIS_POINTS_CAP: u32 = 400;

/// 단련이 능력치에 주는 효과 전체 (상한 적용 뒤). 모두 0 이면 보정 없음이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PassiveEffects {
    pub max_hp_percent: u32,
    pub max_mp_percent: u32,
    pub attack_percent: u32,
    pub accuracy_percent: u32,
    pub defense_flat: u32,
    /// 단검 숙련의 치명타 보정 (1/100 %p). 치명타 식(민첩)에 더하고 `capped_crit_basis_points` 로 자른다.
    pub crit_basis_points: u32,
    /// 활 숙련의 스킬 사거리 보정 (1/4 칸 단위).
    pub bow_range_quarters: u32,
    /// 걷기 단련의 스태미나 최대치 가산.
    pub stamina_max_flat: u32,
    /// 걷기 단련의 달리기 스태미나 소모 감소 (%).
    pub run_drain_reduction_percent: u32,
}

/// 장착한 무기 계열(`weapon`)과 걷기·맷집 단계에서 나오는 효과. 무기 계열 효과는 그 무기를 쥘 때만이다.
pub fn passive_effects(character: &Character, weapon: Option<WeaponType>) -> PassiveEffects {
    // 숙련 항목이 아직 없는 계열은 효과가 없다 (옛 동작). 항목이 생기면 1 단계부터 단계당 공격·명중 +3%.
    let weapon_level = weapon.and_then(|w| weapon_level(character, w));
    let above_first = weapon_level.unwrap_or(1).saturating_sub(1);
    let weapon_level = weapon_level.unwrap_or(0);
    let mastery_percent = weapon_level * PROFICIENCY_PERCENT_PER_LEVEL;
    let walking = character.passives.level(PassiveKind::Walking) - 1;
    let toughness = character.passives.level(PassiveKind::Toughness) - 1;
    let mut effects = PassiveEffects {
        attack_percent: mastery_percent,
        accuracy_percent: mastery_percent,
        max_hp_percent: toughness * 2,
        // 맷집: 3·5 단계마다 방어 +1.
        defense_flat: u32::from(toughness >= 2) + u32::from(toughness >= 4),
        stamina_max_flat: walking * 4,
        run_drain_reduction_percent: walking * 4,
        ..PassiveEffects::default()
    };
    match weapon {
        Some(WeaponType::Sword) => {
            effects.defense_flat += u32::from(weapon_level >= 3) + u32::from(weapon_level >= 5);
        }
        Some(WeaponType::Staff) => effects.max_mp_percent = above_first * 3,
        Some(WeaponType::Dagger) => effects.crit_basis_points = above_first * 100,
        Some(WeaponType::Bow) => effects.bow_range_quarters = above_first,
        None => {}
    }
    effects.max_hp_percent = effects.max_hp_percent.min(MAX_HP_PERCENT_CAP);
    effects.attack_percent = effects.attack_percent.min(ATTACK_ACCURACY_PERCENT_CAP);
    effects.accuracy_percent = effects.accuracy_percent.min(ATTACK_ACCURACY_PERCENT_CAP);
    effects.defense_flat = effects.defense_flat.min(DEFENSE_FLAT_CAP);
    effects.crit_basis_points = effects.crit_basis_points.min(CRIT_BASIS_POINTS_CAP);
    effects
}

/// 능력치 계산에 넘기는 보정 (`Character::effective_stats` 입력).
pub fn passive_bonus(character: &Character, weapon: Option<WeaponType>) -> ProficiencyBonus {
    let effects = passive_effects(character, weapon);
    ProficiencyBonus {
        attack_percent: effects.attack_percent,
        accuracy_percent: effects.accuracy_percent,
        max_hp_percent: effects.max_hp_percent,
        max_mp_percent: effects.max_mp_percent,
        defense_flat: effects.defense_flat,
    }
}

/// 치명타 확률 (1/100 %p): 식 값에 단련 보정을 더하고 하드 상한 45% 로 자른다.
pub fn capped_crit_basis_points(formula: u32, passive: u32) -> u32 {
    formula
        .saturating_add(passive.min(CRIT_BASIS_POINTS_CAP))
        .min(MAX_CRIT_BASIS_POINTS)
}

fn weapon_level(character: &Character, weapon: WeaponType) -> Option<u32> {
    character
        .weapon_proficiency
        .iter()
        .find(|p| p.weapon_type == weapon)
        .map(WeaponProficiency::level)
}
