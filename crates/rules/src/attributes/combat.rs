//! 전투에 쓰는 파생 능력치(치명타 확률·이동 속도·공격 속도)와 그 구성 (design/33, D-130·D-135·D-138).
//! 식은 `living_world_domain::stats` 한 곳에 있고, 이 모듈은 캐릭터에서 입력을 읽어 값과 `parts` 를 만든다.

use living_world_domain::attributes::{AttributeEntry, AttributeId, AttributePart, PartSource};
use living_world_domain::character::{Character, WeaponProficiency};
use living_world_domain::item::{Item, WeaponType};
use living_world_domain::stats::{
    MAX_ATTACK_SPEED, attack_speed_agi_part, attack_speed_mastery_part, crit_basis_points,
    move_speed_percent,
};

use super::weapon_name;

/// 기준 속도 (%). 이동·공격 속도 구성의 `ref = "base"` 항목이 이 값이다.
const BASE_PERCENT: u32 = 100;

/// 전투에 들어가는 파생 능력치 값 (치명타는 1/100 %p, 속도는 %).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatDerived {
    pub crit_basis_points: u32,
    pub move_speed_percent: u32,
    pub attack_speed_percent: u32,
}

/// 공격 속도의 두 부분 (공유 상한 적용 전, %p).
#[derive(Debug, Clone, Copy)]
struct AttackSpeedParts {
    agility: u32,
    mastery: u32,
}

/// 캐릭터의 치명타·이동·공격 속도. 민첩은 스탯 합계(장비 가산 제외)를 쓰고, 공격 속도의 숙련 부분은 장착 무기 계열의 숙련 단계에서 나온다.
pub fn combat_derived(character: &Character, catalog: &[Item]) -> CombatDerived {
    let agility = character.stat_totals(character.level).agility;
    let parts = attack_speed_parts(character, character.weapon_type(catalog));
    CombatDerived {
        crit_basis_points: crit_basis_points(agility),
        move_speed_percent: move_speed_percent(agility),
        attack_speed_percent: (BASE_PERCENT + parts.agility + parts.mastery).min(MAX_ATTACK_SPEED),
    }
}

/// 세 능력치의 값과 구성 목록. 구성 항목의 합이 값이다: 공유 상한으로 잘린 만큼은 숙련 항목에서 먼저, 그다음 민첩 항목에서 뺀다.
pub fn combat_entries(character: &Character, catalog: &[Item]) -> Vec<AttributeEntry> {
    let weapon = character.weapon_type(catalog);
    let derived = combat_derived(character, catalog);
    let parts = attack_speed_parts(character, weapon);
    let overflow = (BASE_PERCENT + parts.agility + parts.mastery).saturating_sub(MAX_ATTACK_SPEED);
    let mastery_kept = parts.mastery.saturating_sub(overflow);
    let agility_kept = parts
        .agility
        .saturating_sub(overflow.saturating_sub(parts.mastery));
    let mut attack_parts = vec![
        stat_part("base", BASE_PERCENT),
        stat_part("agi", agility_kept),
    ];
    if mastery_kept > 0 {
        attack_parts.push(AttributePart {
            source: PartSource::Mastery,
            reference: weapon_name(weapon).to_owned(),
            value: i64::from(mastery_kept),
        });
    }
    vec![
        AttributeEntry {
            id: AttributeId::CritChance,
            value: derived.crit_basis_points,
            parts: vec![stat_part("agi", derived.crit_basis_points)],
        },
        AttributeEntry {
            id: AttributeId::MoveSpeed,
            value: derived.move_speed_percent,
            parts: vec![
                stat_part("base", BASE_PERCENT),
                stat_part("agi", derived.move_speed_percent - BASE_PERCENT),
            ],
        },
        AttributeEntry {
            id: AttributeId::AttackSpeed,
            value: derived.attack_speed_percent,
            parts: attack_parts,
        },
    ]
}

fn stat_part(reference: &str, value: u32) -> AttributePart {
    AttributePart {
        source: PartSource::Stat,
        reference: reference.to_owned(),
        value: i64::from(value),
    }
}

fn attack_speed_parts(character: &Character, weapon: Option<WeaponType>) -> AttackSpeedParts {
    let agility = character.stat_totals(character.level).agility;
    let level = weapon
        .and_then(|w| {
            character
                .weapon_proficiency
                .iter()
                .find(|p| p.weapon_type == w)
        })
        .map_or(0, WeaponProficiency::level);
    AttackSpeedParts {
        agility: attack_speed_agi_part(agility),
        mastery: attack_speed_mastery_part(weapon, level),
    }
}
