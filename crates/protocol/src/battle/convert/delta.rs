//! 프레임 → 컴팩트 델타 변환.

use std::collections::HashMap;

use living_world_domain::EntityId;

use super::super::delta::{
    BattleDelta, DELTA_POSITION_SCALE, DeltaCooldowns, DeltaUnit, UnitSlots,
};
use super::super::frame::{BattleFrame, FrameUnit};

impl BattleDelta {
    /// `previous`(직전 프레임) 대비 `next` 에서 바뀐 유닛만 담은 델타. `previous` 가 없으면 모든 유닛을 담는다.
    /// `slots` 에 없는 유닛은 건너뛴다. 이벤트는 그대로 싣는다.
    pub fn between(
        previous: Option<&BattleFrame>,
        next: &BattleFrame,
        slots: &UnitSlots,
    ) -> BattleDelta {
        let before: HashMap<EntityId, &FrameUnit> = previous
            .map(|frame| frame.units.iter().map(|u| (u.id, u)).collect())
            .unwrap_or_default();
        let mut units = Vec::new();
        let mut cd = Vec::new();
        for unit in &next.units {
            let Some(slot) = slots.slot(unit.id) else {
                continue;
            };
            let old = before.get(&unit.id).copied();
            if old.is_none_or(|old| moved_or_hurt(old, unit)) {
                units.push(delta_unit(slot, unit));
            }
            if old.map_or(!unit.cd.is_empty(), |old| old.cd != unit.cd) {
                cd.push(DeltaCooldowns(slot, unit.cd.clone()));
            }
        }
        BattleDelta {
            battle_id: next.battle_id,
            tick: next.tick,
            units,
            cd,
            events: next.events.clone(),
        }
    }
}

/// 위치·HP·MP·상태 중 하나라도 달라졌는가.
fn moved_or_hurt(old: &FrameUnit, new: &FrameUnit) -> bool {
    old.pos != new.pos || old.hp != new.hp || old.mp != new.mp || old.state != new.state
}

fn delta_unit(slot: u32, unit: &FrameUnit) -> DeltaUnit {
    let scaled = |v: f64| (v * DELTA_POSITION_SCALE).round() as i32;
    DeltaUnit(
        slot,
        scaled(unit.pos[0]),
        scaled(unit.pos[1]),
        unit.hp,
        unit.mp,
        unit.state.code(),
    )
}
