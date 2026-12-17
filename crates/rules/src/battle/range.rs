//! 일반 공격 사거리 (D-901~D-903, 규칙 24). 값은 무기 계열·부대 직업 라인에서 정하고, 몬스터는 근접이다.

use living_world_domain::item::WeaponType;
use living_world_domain::unit::JobLine;

use super::constants::{
    BOW_ATTACK_RANGE, DAGGER_ATTACK_RANGE, MELEE_RANGE, STAFF_ATTACK_RANGE, SWORD_ATTACK_RANGE,
};

/// 무기 일반 공격 사거리: 아이템 `attack_range` 가 있으면 그 값, 없으면 계열 기본값. 무기가 없으면(맨손) 근접이다.
pub fn weapon_attack_range(weapon: Option<WeaponType>, item_range: Option<f64>) -> f64 {
    let Some(weapon) = weapon else {
        return MELEE_RANGE;
    };
    let family = match weapon {
        WeaponType::Sword => SWORD_ATTACK_RANGE,
        WeaponType::Dagger => DAGGER_ATTACK_RANGE,
        WeaponType::Staff => STAFF_ATTACK_RANGE,
        WeaponType::Bow => BOW_ATTACK_RANGE,
    };
    item_range
        .filter(|range| range.is_finite() && *range > 0.0)
        .unwrap_or(family)
}

/// 부대 직업 라인의 일반 공격 사거리: 척후는 활, 마법은 지팡이와 같고 검·방패는 근접이다.
pub fn line_attack_range(line: JobLine) -> f64 {
    match line {
        JobLine::Sword | JobLine::Shield => MELEE_RANGE,
        JobLine::Scout => BOW_ATTACK_RANGE,
        JobLine::Magic => STAFF_ATTACK_RANGE,
    }
}
