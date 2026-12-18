//! 전투 결과가 출전한 부대 유닛의 사기에 주는 영향 (design/24): 승리 +3, 패배 −10(포획 몬스터는 유대감 보정).
//! 도주·무승부는 변화가 없다. 전투 중 이탈(가장자리로 빠진) 유닛은 받지 않는다.

use living_world_protocol::{EventBody, MoraleReason};
use living_world_rules::army::{BattleMorale, apply_battle_morale};
use living_world_rules::battle::{BattleOutcome, Combatant, Side};

use super::super::emit::emit;
use super::super::leadership;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// `won` 은 승리 정산을 이번에 처음 냈는지(전투 ID 당 한 번)다. 패배는 결과만 보고 정한다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport, won: bool) {
    let (result, reason) = match &report.state.outcome {
        Some(BattleOutcome::Victory(_)) if won => (BattleMorale::Won, MoraleReason::BattleWon),
        Some(BattleOutcome::Defeat(_)) => (BattleMorale::Lost, MoraleReason::BattleLost),
        _ => return,
    };
    let fighters = |unit: &&Combatant| {
        unit.side == Side::Allied && !unit.is_player_character && !unit.is_withdrawn()
    };
    // 통솔 효과는 이번 전투가 값을 바꾸기 전의 값으로 읽는다 (`leadership::settle` 가 뒤에 온다).
    let led = leadership::led(state, report.state.units.iter().filter(fighters).count());
    for fighter in report.state.units.iter().filter(fighters) {
        let Some(unit) = state.army.get_mut(fighter.id) else {
            continue;
        };
        let name = unit.name.clone();
        let delta = apply_battle_morale(unit, result, led);
        let morale = unit.upkeep.morale_or_default();
        if delta == 0 {
            continue;
        }
        let text = if delta > 0 {
            format!("{name}의 사기가 올랐다.")
        } else {
            format!("{name}의 사기가 떨어졌다.")
        };
        emit(
            state,
            text,
            EventBody::UnitMoraleChanged {
                unit_id: fighter.id,
                morale,
                delta,
                reason,
            },
        );
    }
}
