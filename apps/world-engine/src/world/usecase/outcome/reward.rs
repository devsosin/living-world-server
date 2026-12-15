//! 승리 보상: 전투 ID 당 한 번 경험치·골드·드롭을 캐릭터에게 준다.

use living_world_domain::ids::ItemId;
use living_world_domain::unit::UnitKind;
use living_world_protocol::{BattleEndInfo, BattleResult, BattleSide};
use living_world_rules::battle::BattleOutcome;
use living_world_rules::growth::party_xp_share;

use super::super::{dungeon, loot};
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 장부에 없는 전투의 보상만 지급하고 플레이어가 받은 경험치를 돌려준다(이미 지급했으면 `None`). 같은 전투를 다시 반영해도 두 번 주지 않는다.
/// 던전 보스 방이면 보스 경험치(`boss_exp`)를 총량에 더해 같은 분할을 탄다(D-053·D-055, 포획 몬스터 몫 50%·레벨 상한은 `monsters::settle`).
/// 경험치는 총량에 파티 규모 배수(D-055)를 곱해 출전자(플레이어와 출전한 포획 몬스터, D-053)에게 균등 분할하고 플레이어 몫만 준다. 골드·드롭은 쓰러뜨린 적 전부의 합이다.
/// 드롭은 한 번의 상태 변경(같은 `state_version`)으로 가방·보류에 나뉘어 들어간다.
pub(super) fn claim(
    state: &mut WorldState,
    report: &BattleReport,
    outcome: &BattleOutcome,
) -> Option<u64> {
    let reward = state.rewards.claim(report.state.battle_id, outcome)?;
    let total = u64::from(reward.experience) + dungeon::boss_exp(state);
    let experience = party_xp_share(total, sharers(state, &report.end));
    state.character.gain_exp(experience);
    state.character.gold = state.character.gold.saturating_add(reward.gold);
    loot::settle_battle_drops(state, &stacks(reward.drops));
    Some(experience)
}

/// 승리 전투에서 플레이어가 받게 될 경험치 몫 (전투 종료 문장용). 승리가 아니면 `None`.
pub(in crate::world::usecase) fn player_share(
    state: &WorldState,
    end: &BattleEndInfo,
) -> Option<u64> {
    let BattleResult::Victory { experience, .. } = &end.result else {
        return None;
    };
    let total = u64::from(*experience) + dungeon::boss_exp(state);
    Some(party_xp_share(total, sharers(state, end)))
}

/// 경험치를 나눠 받는 출전자 수: 플레이어 1 + 이탈하지 않은 포획 몬스터 아군 (쓰러진 몫은 남은 이에게 가지 않는다).
fn sharers(state: &WorldState, end: &BattleEndInfo) -> u64 {
    let tamed = end
        .unit_records
        .iter()
        .filter(|record| record.side == BattleSide::Allied && !record.withdrawn)
        .filter(|record| {
            state
                .army
                .get(record.id)
                .is_some_and(|unit| matches!(unit.kind, UnitKind::CapturedMonster { .. }))
        })
        .count();
    1 + tamed as u64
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
