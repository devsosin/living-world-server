//! 능력치 구성 (design/33 "계산 순서"·"설명 가능성"). 순수 계산이다.
//!
//! 순서: 스탯 합계 → 식(`stats::derive`) → 장비 평면 가산 → 무기 숙련 퍼센트 → 능력치. 식은 한 곳
//! (`living_world_domain::stats`)에만 있고, 이 모듈은 그 결과가 어디서 왔는지(`parts`)를 풀어 쓴다.
//! 합계는 `Character::effective_stats` 와 같다 (테스트가 확인한다).

mod combat;
mod stamina;

use living_world_domain::attributes::{
    AttributeChange, AttributeEntry, AttributeId, AttributePart, Attributes, PartSource, StatEntry,
};
use living_world_domain::character::{Character, ProficiencyBonus};
use living_world_domain::item::{Item, WeaponType};
use living_world_domain::stats::{STAT_IDS, StatId, derive};

pub use combat::{
    CombatDerived, combat_derived, combat_entries, unit_combat_derived, unit_combat_entries,
};
pub use stamina::stamina_entry;

/// 능력치 6종의 순서 (표시 순서).
const ORDER: [AttributeId; 6] = [
    AttributeId::MaxHp,
    AttributeId::MaxMp,
    AttributeId::Attack,
    AttributeId::Defense,
    AttributeId::Accuracy,
    AttributeId::Evasion,
];

/// 스탯 4종의 합계와 구성 (직업·성장·배분). 합계에는 수련과 숨은 단련(design/35 D-154 A)도 들어가지만 구성에는 보이지 않는다.
pub fn stat_entries(character: &Character) -> Vec<StatEntry> {
    let table = character.growth_table();
    let steps = character.level.saturating_sub(1);
    let grown = table.base.grown_milli(table.growth_milli, steps);
    let hidden = character.hidden_bonus();
    STAT_IDS
        .into_iter()
        .map(|id| {
            let base = table.base.get(id);
            let growth = grown.get(id) - base;
            let allocated = character.allocated.get(id);
            let trained = character.trained.get(id);
            StatEntry {
                id,
                total: base + growth + allocated + trained + hidden.get(id),
                base,
                growth,
                allocated,
            }
        })
        .collect()
}

/// 능력치 6종의 값과 구성 목록. `value` 는 `effective_stats` 와 같고 `parts` 의 합이다.
pub fn attribute_entries(
    character: &Character,
    catalog: &[Item],
    proficiency: ProficiencyBonus,
) -> Vec<AttributeEntry> {
    let weapon = character.weapon_type(catalog);
    let formula = derive(character.stat_totals(character.level), weapon);
    let gear: Vec<(&Item, Attributes)> = character
        .equipment
        .worn()
        .filter_map(|id| catalog.iter().find(|item| &item.id == id))
        .map(|item| (item, item.bonus.stats()))
        .collect();
    let before_mastery = gear
        .iter()
        .fold(formula, |sum, (_, bonus)| sum.plus(*bonus));
    let finished = proficiency.apply(before_mastery);
    ORDER
        .into_iter()
        .map(|id| {
            let mut parts = vec![AttributePart {
                source: PartSource::Stat,
                reference: stat_reference(id, weapon).to_owned(),
                value: i64::from(pick(formula, id)),
            }];
            for (item, bonus) in &gear {
                let value = pick(*bonus, id);
                if value > 0 {
                    parts.push(AttributePart {
                        source: PartSource::Gear,
                        reference: item.id.0.clone(),
                        value: i64::from(value),
                    });
                }
            }
            let mastery = i64::from(pick(finished, id)) - i64::from(pick(before_mastery, id));
            if mastery != 0 {
                // 공격·명중의 퍼센트는 무기 숙련, HP·MP·방어는 단련(맷집·무기 보조 효과)이다.
                let (source, reference) = match id {
                    AttributeId::Attack | AttributeId::Accuracy => {
                        (PartSource::Mastery, weapon_name(weapon))
                    }
                    _ => (PartSource::Passive, "passives"),
                };
                parts.push(AttributePart {
                    source,
                    reference: reference.to_owned(),
                    value: mastery,
                });
            }
            AttributeEntry {
                id,
                value: pick(finished, id),
                parts,
            }
        })
        .collect()
}

/// 미배분 포인트 `amount` 를 `stat` 에 쓰면 능력치가 어떻게 바뀌는가 (상태는 바꾸지 않는다).
/// 바뀌는 능력치만 돌려준다. 포인트가 모자라도 "쓴다면"의 값을 보여 주므로 검증은 호출자가 한다.
pub fn preview_allocation(
    character: &Character,
    catalog: &[Item],
    proficiency: ProficiencyBonus,
    stat: StatId,
    amount: u32,
) -> Vec<AttributeChange> {
    allocation_effects(character, catalog, proficiency, stat, amount)
        .into_iter()
        .filter(|change| change.before != change.after)
        .collect()
}

/// `preview_allocation` 과 같은 계산이되 능력치 6종과 파생 3종(치명타·이동·공격 속도) 모두를 표시 순서로 돌려준다 (안 바뀌는 것 포함).
pub fn allocation_effects(
    character: &Character,
    catalog: &[Item],
    proficiency: ProficiencyBonus,
    stat: StatId,
    amount: u32,
) -> Vec<AttributeChange> {
    let before = character.effective_stats(catalog, proficiency);
    let mut next = character.clone();
    next.allocated = next.allocated.with_added(stat, amount);
    let after = next.effective_stats(catalog, proficiency);
    let derived_before = combat_derived(character, catalog);
    let derived_after = combat_derived(&next, catalog);
    let mut changes: Vec<AttributeChange> = ORDER
        .into_iter()
        .map(|id| AttributeChange {
            id,
            before: pick(before, id),
            after: pick(after, id),
        })
        .collect();
    changes.extend([
        AttributeChange {
            id: AttributeId::CritChance,
            before: derived_before.crit_basis_points,
            after: derived_after.crit_basis_points,
        },
        AttributeChange {
            id: AttributeId::MoveSpeed,
            before: derived_before.move_speed_percent,
            after: derived_after.move_speed_percent,
        },
        AttributeChange {
            id: AttributeId::AttackSpeed,
            before: derived_before.attack_speed_percent,
            after: derived_after.attack_speed_percent,
        },
    ]);
    changes
}

fn pick(attributes: Attributes, id: AttributeId) -> u32 {
    match id {
        AttributeId::MaxHp => attributes.max_hp,
        AttributeId::MaxMp => attributes.max_mp,
        AttributeId::Attack => attributes.attack,
        AttributeId::Defense => attributes.defense,
        AttributeId::Accuracy => attributes.accuracy,
        AttributeId::Evasion => attributes.evasion,
        // 파생 3종은 `Attributes` 에 없다 (`combat` 모듈이 만든다). 배분 미리보기는 6종만 돈다.
        AttributeId::CritChance
        | AttributeId::MoveSpeed
        | AttributeId::AttackSpeed
        | AttributeId::StaminaMax => 0,
    }
}

/// 식에 쓰인 스탯 (`derive` 의 식과 같은 순서로 읽는다).
fn stat_reference(id: AttributeId, weapon: Option<WeaponType>) -> &'static str {
    match id {
        AttributeId::MaxHp => "vit",
        AttributeId::MaxMp => "int",
        AttributeId::Defense => "str+vit",
        AttributeId::Accuracy | AttributeId::Evasion => "agi",
        AttributeId::CritChance | AttributeId::MoveSpeed | AttributeId::AttackSpeed => "agi",
        AttributeId::StaminaMax => "vit",
        AttributeId::Attack => match weapon {
            Some(WeaponType::Dagger | WeaponType::Bow) => "str+agi",
            Some(WeaponType::Staff) => "int",
            Some(WeaponType::Sword) | None => "str",
        },
    }
}

pub(super) fn weapon_name(weapon: Option<WeaponType>) -> &'static str {
    match weapon {
        Some(WeaponType::Sword) => "sword",
        Some(WeaponType::Staff) => "staff",
        Some(WeaponType::Dagger) => "dagger",
        Some(WeaponType::Bow) => "bow",
        None => "none",
    }
}

#[cfg(test)]
mod tests;
