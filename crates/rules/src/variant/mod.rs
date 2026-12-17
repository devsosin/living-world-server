//! 개체 변이 규칙 (D-045 B): 결정론 굴림, 개체 능력치, 특성 효과 핸들러, 포획 확률·경험치 배수. 순수 계산이다.

mod constants;
mod effect;
mod roll;

pub use constants::{
    CAPTURE_PERCENT, EFFECT_PERCENT, LEGENDARY_BELOW, RARE_BELOW, RARITY_SPAN, UNCOMMON_BELOW,
    XP_PERCENT,
};
pub use effect::{
    TraitEffects, capture_percent, describe, effect_value, resolve_effects, scaled, scaled_xp,
    variant_on, variant_stats, xp_percent,
};
pub use roll::{hash, roamer_member_key, roll_rarity, roll_stat_rolls, roll_variant};

#[cfg(test)]
mod tests;
