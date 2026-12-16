//! 일반 공격: 명중 확률과 피해.

use living_world_domain::attributes::Attributes;

use super::constants::{HIT_CHANCE_PER_POINT, MAX_HIT_CHANCE, MIN_DAMAGE, MIN_HIT_CHANCE};

/// `clamp(기본 + 명중 − 회피, 5%, 95%)`. 지형 보정은 없다.
pub fn hit_chance(base: f64, attacker: &Attributes, defender: &Attributes) -> f64 {
    let points = f64::from(attacker.accuracy) - f64::from(defender.evasion);
    (base + points * HIT_CHANCE_PER_POINT).clamp(MIN_HIT_CHANCE, MAX_HIT_CHANCE)
}

/// 명중 시 피해: `max(최소 피해, 공격 − 방어)`.
pub fn damage(attacker: &Attributes, defender: &Attributes) -> u32 {
    attacker
        .attack
        .saturating_sub(defender.defense)
        .max(MIN_DAMAGE)
}
