//! 스태미나 최대치의 값과 구성 (design/33 "체력", D-197): `60 + 5 × 체력` + 걷기 단련 가산.

use living_world_domain::attributes::{AttributeEntry, AttributeId, AttributePart, PartSource};
use living_world_domain::character::Character;
use living_world_domain::stats::stamina_max;

use crate::passive::passive_effects;
use crate::stamina::stamina_max_of;

/// 스태미나 최대치 항목: 체력 식 몫(`vit`)과 걷기 단련 몫(`passives`)이고, 합이 `stamina_max_of` 와 같다.
pub fn stamina_entry(character: &Character) -> AttributeEntry {
    let vitality = character.stat_totals(character.level).vitality;
    let mut parts = vec![AttributePart {
        source: PartSource::Stat,
        reference: "vit".to_owned(),
        value: i64::from(stamina_max(vitality)),
    }];
    let passive = passive_effects(character, None).stamina_max_flat;
    if passive > 0 {
        parts.push(AttributePart {
            source: PartSource::Passive,
            reference: "passives".to_owned(),
            value: i64::from(passive),
        });
    }
    AttributeEntry {
        id: AttributeId::StaminaMax,
        value: stamina_max_of(character),
        parts,
    }
}
