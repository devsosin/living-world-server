//! 특성 효과 핸들러: 효과 유형마다 하나. 유형을 더하면 아래 `match` 가 컴파일 오류로 알려 준다.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::StatKind;
use living_world_domain::monster::{MonsterSpecies, Rarity, TraitEffect, Variant, VariantTraitDef};

use super::constants::{CAPTURE_PERCENT, EFFECT_PERCENT, VALUE_PLACEHOLDER, XP_PERCENT};
use super::roll::rarity_index;

/// 개체 특성이 전투에 주는 효과의 합 (SRV-115). 모두 등급 배율을 곱한 정수이고 특성이 없으면 0 이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TraitEffects {
    /// 치명타 확률 가산 (%p).
    pub crit_points: u32,
    /// 이동 속도 가산 (%).
    pub speed_percent: u32,
    /// 무리 사냥 위력 가산 (공격력 대비 %p).
    pub pack_hunt_power: u32,
    /// 돌진 첫 타 위력 가산 (%p).
    pub charge_power: u32,
    /// 돌진 재사용 대기 감소 (%).
    pub charge_cooldown_cut: u32,
    /// 드롭 골드 증가 (%).
    pub drop_gold_percent: u32,
}

impl TraitEffects {
    /// 종 이동 속도(%)에 특성 가산을 곱한다: `기본 × (100 + 가산) ÷ 100` (소수 버림).
    pub fn speed(self, base: u32) -> u32 {
        u32::try_from(u64::from(base) * u64::from(100 + self.speed_percent) / 100)
            .unwrap_or(u32::MAX)
    }

    /// 처치 드롭 골드에 특성 가산을 곱한다 (소수 버림).
    pub fn gold(self, base: u32) -> u32 {
        u32::try_from(u64::from(base) * u64::from(100 + self.drop_gold_percent) / 100)
            .unwrap_or(u32::MAX)
    }

    /// 어떤 효과도 없는가 (일반 개체).
    pub fn is_empty(self) -> bool {
        self == TraitEffects::default()
    }
}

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
) -> Attributes {
    let base = variant
        .and_then(|variant| variant.stat_rolls)
        .map_or(species.stats, |rolls| rolls.apply(species.stats));
    let leveled = species
        .growth
        .map_or(base, |growth| growth.stats_at(base, level));
    let Some(variant) = variant else {
        return leveled;
    };
    apply_stat_traits(leveled, variant, traits)
}

/// 스탯 시트 유닛의 능력치(스탯에서 식으로 나온 값)에 개체 변이를 얹는다: 편차 → 능력치 특성 보정.
/// 변이가 없으면 입력 그대로다. 성장은 이미 스탯에 들어 있으므로 레벨 성장표는 쓰지 않는다.
pub fn variant_on(
    derived: Attributes,
    variant: Option<&Variant>,
    traits: &[VariantTraitDef],
) -> Attributes {
    let Some(variant) = variant else {
        return derived;
    };
    let rolled = variant
        .stat_rolls
        .map_or(derived, |rolls| rolls.apply(derived));
    apply_stat_traits(rolled, variant, traits)
}

fn apply_stat_traits(
    stats: Attributes,
    variant: &Variant,
    traits: &[VariantTraitDef],
) -> Attributes {
    stat_effects(variant, traits)
        .into_iter()
        .fold(stats, |stats, (stat, percent)| bump(stats, stat, percent))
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

fn bump(mut stats: Attributes, stat: StatKind, percent: u32) -> Attributes {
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

/// 개체의 전투 효과를 카탈로그 정의에서 모은다. 효과 유형마다 이 `match` 의 한 갈래가 핸들러다.
/// 능력치 효과(`StatPercent`)는 `variant_stats` 가 이미 반영했으므로 여기서는 건너뛴다.
/// 카탈로그에서 사라진 특성 ID 는 무시한다.
pub fn resolve_effects(variant: &Variant, traits: &[VariantTraitDef]) -> TraitEffects {
    let mut total = TraitEffects::default();
    for info in &variant.traits {
        let Some(def) = traits.iter().find(|def| def.id == info.id) else {
            continue;
        };
        for effect in &def.effects {
            let value = scaled(effect_value(effect), variant.rarity);
            match effect {
                TraitEffect::StatPercent { .. } => {}
                TraitEffect::CritChance { .. } => total.crit_points += value,
                TraitEffect::MoveSpeedPercent { .. } => total.speed_percent += value,
                TraitEffect::SkillPower { skill, .. } => match skill.as_str() {
                    "pack_hunt" => total.pack_hunt_power += value,
                    "charge" => total.charge_power += value,
                    _ => {}
                },
                TraitEffect::SkillCooldownCut { skill, .. } => {
                    if skill == "charge" {
                        total.charge_cooldown_cut += value;
                    }
                }
                TraitEffect::DropGoldPercent { .. } => total.drop_gold_percent += value,
            }
        }
    }
    total
}
