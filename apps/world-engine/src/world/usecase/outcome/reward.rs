//! 승리 보상: 전투 ID 당 한 번 경험치·골드·드롭을 캐릭터에게 준다.

use living_world_rules::battle::BattleOutcome;

use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 장부에 없는 전투의 보상만 지급한다. 같은 전투를 다시 반영해도 두 번 주지 않는다.
pub(super) fn claim(state: &mut WorldState, report: &BattleReport, outcome: &BattleOutcome) {
    let Some(reward) = state.rewards.claim(report.state.battle_id, outcome) else {
        return;
    };
    state
        .character
        .gain_exp(u64::from(reward.experience), &state.catalog.skills);
    state.character.gold = state.character.gold.saturating_add(reward.gold);
    for item in reward.drops {
        state.character.inventory.add(item, 1);
    }
}
