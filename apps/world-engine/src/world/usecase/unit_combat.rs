//! 부대 유닛의 능력치 기반 치명타·이동·공격 속도 (design/33, D-138·D-139, 소유자 2026-12-17).
//! 전투 설정(`engage::setup`)과 부대 스냅샷이 같은 값을 쓰도록 한 곳에서 계산한다.

use living_world_domain::attributes::AttributeEntry;
use living_world_domain::monster::SPEED_PERCENT_BASE;
use living_world_domain::unit::{Unit, UnitKind};
use living_world_rules::attributes::{CombatDerived, unit_combat_derived, unit_combat_entries};
use living_world_rules::variant::{TraitEffects, resolve_effects};

use crate::world::types::WorldState;

/// 스탯 시트가 있는 유닛의 민첩과 기준 이동 속도. 시트가 없으면 `None` (옛 종 값 그대로).
/// 포획 몬스터의 기준 이동 속도는 종 속도에 개체 변이 가산을 곱한 값이고, 그 밖은 100 이다.
fn inputs(state: &WorldState, unit: &Unit) -> Option<(u32, u32)> {
    let agility = unit.sheet.totals(unit.growth.level_or_default())?.agility;
    let base = match &unit.kind {
        UnitKind::CapturedMonster { species } => {
            let species = state.catalog.species(species)?;
            let effects = unit
                .growth
                .variant
                .as_ref()
                .map_or_else(TraitEffects::default, |variant| {
                    resolve_effects(variant, &state.catalog.variant_traits)
                });
            effects.speed(species.speed())
        }
        UnitKind::Mercenary | UnitKind::Soldier => SPEED_PERCENT_BASE,
    };
    Some((agility, base))
}

/// 전투에 싣는 세 값. 시트가 없으면 `None`.
pub(super) fn derived(state: &WorldState, unit: &Unit) -> Option<CombatDerived> {
    let (agility, base) = inputs(state, unit)?;
    Some(unit_combat_derived(agility, base))
}

/// 스냅샷의 `army.units[].attributes[]`. 시트가 없으면 비어 있다.
pub(super) fn entries(state: &WorldState, unit: &Unit) -> Vec<AttributeEntry> {
    inputs(state, unit)
        .map(|(agility, base)| unit_combat_entries(agility, base))
        .unwrap_or_default()
}
