//! 승리 보상: 전투 ID 당 한 번 경험치·골드·드롭을 캐릭터에게 준다.

use living_world_domain::ids::ItemId;
use living_world_rules::battle::BattleOutcome;

use super::super::loot;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 장부에 없는 전투의 보상만 지급하고 플레이어가 받은 경험치를 돌려준다(이미 지급했으면 `None`). 같은 전투를 다시 반영해도 두 번 주지 않는다.
/// 드롭은 한 번의 상태 변경(같은 `state_version`)으로 가방·보류에 나뉘어 들어간다.
pub(super) fn claim(
    state: &mut WorldState,
    report: &BattleReport,
    outcome: &BattleOutcome,
) -> Option<u64> {
    let reward = state.rewards.claim(report.state.battle_id, outcome)?;
    let experience = u64::from(reward.experience);
    state.character.gain_exp(experience);
    state.character.gold = state.character.gold.saturating_add(reward.gold);
    loot::settle_battle_drops(state, &stacks(reward.drops));
    Some(experience)
}

/// 같은 아이템을 합친다 (처음 나온 순서 유지).
fn stacks(drops: Vec<ItemId>) -> Vec<(ItemId, u32)> {
    let mut stacks: Vec<(ItemId, u32)> = Vec::new();
    for item in drops {
        match stacks.iter_mut().find(|(known, _)| *known == item) {
            Some((_, count)) => *count += 1,
            None => stacks.push((item, 1)),
        }
    }
    stacks
}
