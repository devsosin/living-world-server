//! 일반 공격: 명중 확률과 피해. 규칙 버전 17 부터 식이 바뀌어(D-138) 버전별 함수를 둔다.
//! 16 이하는 옛 기록을 다시 돌리려고 옛 식을 그대로 둔다.

use living_world_domain::attributes::Attributes;

use super::constants::{
    DAMAGE_FLOOR_PERCENT, HIT_CHANCE_PER_POINT, HIT_CHANCE_SOFTENER, HIT_CHANCE_SPREAD,
    LEGACY_RULE_VERSION, MAX_HIT_CHANCE, MIN_DAMAGE, MIN_HIT_CHANCE,
};

/// 옛 식(16 이하): `clamp(기본 + 명중 − 회피, 5%, 95%)`. 지형 보정은 없다.
pub fn hit_chance(base: f64, attacker: &Attributes, defender: &Attributes) -> f64 {
    let points = f64::from(attacker.accuracy) - f64::from(defender.evasion);
    (base + points * HIT_CHANCE_PER_POINT).clamp(MIN_HIT_CHANCE, MAX_HIT_CHANCE)
}

/// 규칙 버전의 명중 확률. 17 부터는 비율식 `clamp(기본 + 0.5 × (명중 − 회피) ÷ (명중 + 회피 + 20), 5%, 95%)`
/// 이라 수치가 커져도 "상대보다 몇 배 높은가"로 읽힌다 (같은 값이면 언제나 기본값).
pub fn hit_chance_at(
    rule_version: u32,
    base: f64,
    attacker: &Attributes,
    defender: &Attributes,
) -> f64 {
    if rule_version <= LEGACY_RULE_VERSION {
        return hit_chance(base, attacker, defender);
    }
    let (accuracy, evasion) = (f64::from(attacker.accuracy), f64::from(defender.evasion));
    let ratio = (accuracy - evasion) / (accuracy + evasion + HIT_CHANCE_SOFTENER);
    (base + HIT_CHANCE_SPREAD * ratio).clamp(MIN_HIT_CHANCE, MAX_HIT_CHANCE)
}

/// 옛 식(16 이하) 명중 시 피해: `max(최소 피해, 공격 − 방어)`.
pub fn damage(attacker: &Attributes, defender: &Attributes) -> u32 {
    attacker
        .attack
        .saturating_sub(defender.defense)
        .max(MIN_DAMAGE)
}

/// 규칙 버전의 명중 시 피해. 17 부터는 방어가 아무리 높아도 공격의 20% 는 들어간다.
pub fn damage_at(rule_version: u32, attacker: &Attributes, defender: &Attributes) -> u32 {
    strike_at(rule_version, u64::from(attacker.attack), defender.defense)
}

/// 위력이 반영된 공격값 `power` 에서 방어를 뺀 피해 (스킬 공통). 17 부터는 `power` 의 20% 하한이 있다.
pub(super) fn strike_at(rule_version: u32, power: u64, defense: u32) -> u32 {
    let raw = power.saturating_sub(u64::from(defense));
    let floor = if rule_version <= LEGACY_RULE_VERSION {
        0
    } else {
        power * DAMAGE_FLOOR_PERCENT / 100
    };
    u32::try_from(raw.max(floor))
        .unwrap_or(u32::MAX)
        .max(MIN_DAMAGE)
}
