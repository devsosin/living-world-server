//! 스탯 시트 유닛의 능력치 계산·배분·고용 희귀도 (design/33 "부대 유닛의 스탯과 직업"). 순수 계산이다.
//!
//! 능력치 = `derive(스탯 합계, 무기 없음)` 에 (포획 몬스터는) 개체 변이를 얹은 값이다. 시트가 없는 유닛은
//! 건드리지 않는다 (옛 저장본은 `Unit.stats` 가 능력치의 전부다).

use living_world_domain::attributes::{AttributeChange, AttributeId, Attributes};
use living_world_domain::monster::{Rarity, Variant, VariantTraitDef};
use living_world_domain::stats::StatId;
use living_world_domain::unit::{RECRUIT_RARITY_PERMILLE, Unit, UnitAllocateError, UnitRarity};

use crate::variant::{hash, variant_on};

/// 능력치 표시 순서 (`allocation_effects` 와 같다).
const ORDER: [AttributeId; 6] = [
    AttributeId::MaxHp,
    AttributeId::MaxMp,
    AttributeId::Attack,
    AttributeId::Defense,
    AttributeId::Accuracy,
    AttributeId::Evasion,
];

/// 시트가 있는 유닛의 지금 레벨 능력치. 시트가 없으면 `None`.
pub fn sheet_attributes(unit: &Unit, traits: &[VariantTraitDef]) -> Option<Attributes> {
    let derived = unit.sheet.derived(unit.growth.level_or_default())?;
    Some(variant_on(derived, unit.growth.variant.as_ref(), traits))
}

/// 능력치 캐시(`Unit.stats`)를 시트에서 다시 채운다. 최대 HP 가 늘어난 만큼 현재 HP 도 늘린다 (전부 회복은 아니다).
/// 시트가 없으면 아무것도 하지 않고 `None`.
pub fn refresh_sheet_stats(unit: &mut Unit, traits: &[VariantTraitDef]) -> Option<Attributes> {
    let stats = sheet_attributes(unit, traits)?;
    let hp_gain = stats.max_hp.saturating_sub(unit.stats.max_hp);
    unit.stats = stats;
    unit.hp = unit.hp.saturating_add(hp_gain).min(stats.max_hp);
    Some(stats)
}

/// 미배분 포인트 1개를 한 스탯에 확정하고 능력치 캐시를 다시 채운다. 바뀐 능력치의 전후 값을 돌려준다.
/// 현재 HP 는 그대로이고 최대치만 는다 (플레이어와 같다). 거절이면 유닛은 그대로다.
///
/// # Errors
/// `UnitStatSheet::allocate` 의 거절.
pub fn allocate_unit_stat(
    unit: &mut Unit,
    stat: StatId,
    traits: &[VariantTraitDef],
) -> Result<Vec<AttributeChange>, UnitAllocateError> {
    let level = unit.growth.level_or_default();
    let before = sheet_attributes(unit, traits).ok_or(UnitAllocateError::NoStatSystem)?;
    unit.sheet.allocate(stat, level)?;
    let after = sheet_attributes(unit, traits).unwrap_or(before);
    unit.stats = after;
    unit.hp = unit.hp.min(after.max_hp);
    Ok(attribute_changes(before, after))
}

/// 바뀐 능력치의 전후 값 (표시 순서, 같은 값은 뺀다).
pub(super) fn attribute_changes(before: Attributes, after: Attributes) -> Vec<AttributeChange> {
    ORDER
        .into_iter()
        .map(|id| AttributeChange {
            id,
            before: pick(before, id),
            after: pick(after, id),
        })
        .filter(|change| change.before != change.after)
        .collect()
}

/// 용병 고용 때의 희귀도: `해시(월드 시드, 유닛 ID, 프리셋 ID + 주점 후보 칸)` 로 정하는 결정론 굴림 (75/20/4.5/0.5%).
/// 같은 입력이면 늘 같은 값이다. 후보 칸(`slot`)이 들어가 있어 고용 전 표시(#368)가 같은 입력으로 계산할 수 있다.
pub fn recruit_rarity(world_seed: u64, key: u64, preset_id: &str, slot: usize) -> UnitRarity {
    let purpose = format!("recruit_rarity:{preset_id}:{slot}");
    let roll = hash(world_seed, key, &purpose) % 1000;
    let mut edge = 0;
    for (rarity, permille) in UnitRarity::ALL.into_iter().zip(RECRUIT_RARITY_PERMILLE) {
        edge += permille;
        if roll < edge {
            return rarity;
        }
    }
    UnitRarity::Common
}

/// 포획 몬스터의 희귀도: 개체 변이 등급에서 온다 (열린 질문 182 의 추천안): 변이 없음 → 일반, 특이 → 희귀, 희귀 → 영웅, 전설 → 전설.
pub fn tamed_rarity(variant: Option<&Variant>) -> UnitRarity {
    match variant.and_then(|variant| variant.rarity) {
        None => UnitRarity::Common,
        Some(Rarity::Uncommon) => UnitRarity::Rare,
        Some(Rarity::Rare) => UnitRarity::Epic,
        Some(Rarity::Legendary) => UnitRarity::Legendary,
    }
}

fn pick(attributes: Attributes, id: AttributeId) -> u32 {
    match id {
        AttributeId::MaxHp => attributes.max_hp,
        AttributeId::MaxMp => attributes.max_mp,
        AttributeId::Attack => attributes.attack,
        AttributeId::Defense => attributes.defense,
        AttributeId::Accuracy => attributes.accuracy,
        AttributeId::Evasion => attributes.evasion,
        AttributeId::CritChance | AttributeId::MoveSpeed | AttributeId::AttackSpeed => 0,
    }
}
