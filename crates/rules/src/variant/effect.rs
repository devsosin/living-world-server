//! 특성 효과 핸들러: 효과 유형마다 하나. 유형을 더하면 아래 `match` 가 컴파일 오류로 알려 준다.

use living_world_domain::character::StatKind;
use living_world_domain::monster::{MonsterSpecies, Rarity, TraitEffect, Variant, VariantTraitDef};
use living_world_domain::stats::Stats;

use super::constants::{CAPTURE_PERCENT, EFFECT_PERCENT, VALUE_PLACEHOLDER, XP_PERCENT};
use super::roll::rarity_index;

/// 등급 배율을 곱한 효과 값 (정수, 소수 버림). 일반 개체는 배율이 없어 0 배다.
pub fn scaled(value: u32, rarity: Option<Rarity>) -> u32 {
    rarity.map_or(0, |rarity| {
        value * EFFECT_PERCENT[rarity_index(rarity)] / 100
    })
}

/// 효과의 기본 값 (배율 전).
pub fn effect_value(effect: &TraitEffect) -> u32 {
    match effect {
        TraitEffect::StatPercent { percent, .. }
        | TraitEffect::MoveSpeedPercent { percent }
        | TraitEffect::SkillPower { percent, .. }
        | TraitEffect::SkillCooldownCut { percent, .. }
        | TraitEffect::DropGoldPercent { percent } => *percent,
        TraitEffect::CritChance { points } => *points,
    }
}

/// 설명 문구: `{}` 를 첫 효과의 등급 배율 값으로 바꾼다 (등급이 없으면 ×1.0 값).
pub fn describe(def: &VariantTraitDef, rarity: Option<Rarity>) -> String {
    let base = def.effects.first().map_or(0, effect_value);
    let value = rarity.map_or(base, |rarity| scaled(base, Some(rarity)));
    def.description
        .replace(VALUE_PLACEHOLDER, &value.to_string())
}

/// 종 기본(1레벨) 능력치에서 시작한 개체 능력치: 편차 → 레벨 성장 → 능력치 특성 보정.
/// 변이가 없으면 `species.stats_at(level)` 과 같다 (일반 개체와 옛 저장본의 결과가 변하지 않는다).
pub fn variant_stats(
    species: &MonsterSpecies,
    level: u32,
    variant: Option<&Variant>,
    traits: &[VariantTraitDef],
) -> Stats {
    let base = variant
        .and_then(|variant| variant.stat_rolls)
        .map_or(species.stats, |rolls| rolls.apply(species.stats));
    let leveled = species
        .growth
        .map_or(base, |growth| growth.stats_at(base, level));
    let Some(variant) = variant else {
        return leveled;
    };
    stat_effects(variant, traits)
        .into_iter()
        .fold(leveled, |stats, (stat, percent)| bump(stats, stat, percent))
}

/// 개체가 가진 능력치 특성 효과: `(능력치, 배율 적용 %)`.
fn stat_effects(variant: &Variant, traits: &[VariantTraitDef]) -> Vec<(StatKind, u32)> {
    let mut found = Vec::new();
    for info in &variant.traits {
        let Some(def) = traits.iter().find(|def| def.id == info.id) else {
            continue;
        };
        for effect in &def.effects {
            match effect {
                TraitEffect::StatPercent { stat, percent } => {
                    found.push((*stat, scaled(*percent, variant.rarity)));
                }
                // 전투 효과는 `battle` 쪽 핸들러가 읽는다 (SRV-115).
                TraitEffect::CritChance { .. }
                | TraitEffect::MoveSpeedPercent { .. }
                | TraitEffect::SkillPower { .. }
                | TraitEffect::SkillCooldownCut { .. }
                | TraitEffect::DropGoldPercent { .. } => {}
            }
        }
    }
    found
}

fn bump(mut stats: Stats, stat: StatKind, percent: u32) -> Stats {
    let apply = |value: u32| {
        u32::try_from((u64::from(value) * u64::from(100 + percent) + 50) / 100).unwrap_or(u32::MAX)
    };
    match stat {
        StatKind::MaxHp => stats.max_hp = apply(stats.max_hp),
        StatKind::MaxMp => stats.max_mp = apply(stats.max_mp),
        StatKind::Attack => stats.attack = apply(stats.attack),
        StatKind::Defense => stats.defense = apply(stats.defense),
        StatKind::Accuracy => stats.accuracy = apply(stats.accuracy),
        StatKind::Evasion => stats.evasion = apply(stats.evasion),
    }
    stats
}

/// 포획 확률 배수 (%): 일반 100.
pub fn capture_percent(rarity: Option<Rarity>) -> u32 {
    rarity.map_or(100, |rarity| CAPTURE_PERCENT[rarity_index(rarity)])
}

/// 처치·포획 경험치 배수 (%): 일반 100.
pub fn xp_percent(rarity: Option<Rarity>) -> u32 {
    rarity.map_or(100, |rarity| XP_PERCENT[rarity_index(rarity)])
}

/// 보상 경험치에 등급 배수를 곱한다 (소수 버림).
pub fn scaled_xp(base: u32, rarity: Option<Rarity>) -> u32 {
    u32::try_from(u64::from(base) * u64::from(xp_percent(rarity)) / 100).unwrap_or(u32::MAX)
}
