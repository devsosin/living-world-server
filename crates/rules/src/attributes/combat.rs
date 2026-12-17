//! 전투에 쓰는 파생 능력치(치명타 확률·이동 속도)와 그 구성 (design/33, D-138). 식은 `living_world_domain::stats`
//! 한 곳에 있고, 이 모듈은 캐릭터에서 입력을 읽어 값과 `parts` 를 만든다.

use living_world_domain::attributes::{AttributeEntry, AttributeId, AttributePart, PartSource};
use living_world_domain::character::Character;
use living_world_domain::stats::{crit_basis_points, move_speed_percent};

/// 기준 이동 속도 (%). 이동 속도 구성의 `ref = "base"` 항목이 이 값이다.
const BASE_PERCENT: u32 = 100;

/// 전투에 들어가는 파생 능력치 값 (치명타는 1/100 %p, 이동 속도는 %).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatDerived {
    pub crit_basis_points: u32,
    pub move_speed_percent: u32,
}

/// 캐릭터의 치명타·이동 속도. 민첩은 스탯 합계(장비 가산 제외)를 쓴다.
pub fn combat_derived(character: &Character) -> CombatDerived {
    let agility = character.stat_totals(character.level).agility;
    CombatDerived {
        crit_basis_points: crit_basis_points(agility),
        move_speed_percent: move_speed_percent(agility),
    }
}

/// 두 능력치의 값과 구성 목록. 구성 항목의 합이 값이다.
pub fn combat_entries(character: &Character) -> Vec<AttributeEntry> {
    let derived = combat_derived(character);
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
    ]
}

fn stat_part(reference: &str, value: u32) -> AttributePart {
    AttributePart {
        source: PartSource::Stat,
        reference: reference.to_owned(),
        value: i64::from(value),
    }
}
