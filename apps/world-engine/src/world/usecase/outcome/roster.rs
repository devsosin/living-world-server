//! 전투가 끝난 시점의 HP·MP·부상을 캐릭터와 부대에 옮긴다.

use living_world_domain::unit::UnitStatus;
use living_world_rules::battle::Side;

use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 아군 전투원의 남은 HP·MP 를 반영하고, 기록에서 부상으로 표시된 부대 유닛은 부상 상태로 둔다.
pub(super) fn sync(state: &mut WorldState, report: &BattleReport) {
    for fighter in report
        .state
        .units
        .iter()
        .filter(|unit| unit.side == Side::Allied)
    {
        if fighter.is_player_character {
            state.character.hp = fighter.hp;
            state.character.mp = fighter.mp;
        } else if let Some(unit) = state.army.get_mut(fighter.id) {
            unit.hp = fighter.hp;
        }
    }
    for record in report
        .end
        .unit_records
        .iter()
        .filter(|record| record.injured)
    {
        if let Some(unit) = state.army.get_mut(record.id) {
            unit.status = UnitStatus::Injured;
        }
    }
}
