//! 공동 전투의 결과를 멤버별로 가른다: 멤버는 자기 유닛(캐릭터·소유한 부대 유닛·포획한 개체)과 적의 기록만 받는다.
//! 한 전투 상태와 종료 정보에서 멤버마다 `BattleReport` 를 만들어 월드의 종료 훅이 자기 캐릭터 몫만 반영하게 한다 (D-188).
//! 보상은 D-189 C: 참가 조건을 채운 멤버만 승리 보상을 받고(경험치는 균등 분할, 골드·드롭은 각자 굴린 몫),
//! 못 채운 멤버의 몫은 사라진다. 기여도는 결과에 보여 주기만 한다.

use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_domain::ids::ItemId;
use living_world_protocol::{
    BattleEndInfo, BattleResult, BattleSide, ContributionInfo, PartyEndInfo,
};
use living_world_rules::battle::split::MemberRecord;
use living_world_rules::battle::{BattleOutcome, BattleReward, BattleState, Side};

use super::types::BattleReport;

/// `members` 의 멤버마다 자기 몫의 보고서 (멤버 순서). 멤버가 하나면 보고서를 그대로 쓴다 (단독 전투와 같은 길).
/// `connected` 는 플레이어 유닛마다 직접 조종한 틱 수다. 경험치를 나눌 인원(`party.sharers`)은 월드의 부대 정보가
/// 있어야 알 수 있어 0 으로 두고 호출자가 채운다.
pub(super) fn member_reports(
    report: &BattleReport,
    members: &[u64],
    connected: &[(EntityId, u32)],
) -> Vec<(u64, BattleReport)> {
    if let [only] = members {
        return vec![(*only, report.clone())];
    }
    let records: Vec<MemberRecord> = members
        .iter()
        .map(|&member| record_of(&report.state, member, connected))
        .collect();
    let contributions: Vec<ContributionInfo> = records
        .iter()
        .map(|record| ContributionInfo {
            character: record.member,
            damage_dealt: record.damage_dealt,
            damage_taken: record.damage_taken,
            participated: record.participated(report.end.tick),
        })
        .collect();
    members
        .iter()
        .zip(&contributions)
        .map(|(&member, mine)| {
            let party = PartyEndInfo {
                sharers: 0,
                contributions: contributions.clone(),
                my_reward: None,
            };
            (member, view(report, member, mine.participated, party))
        })
        .collect()
}

/// 멤버 한 명의 기록: 캐릭터 유닛과 그가 부리는 유닛에서 모은다.
fn record_of(state: &BattleState, member: u64, connected: &[(EntityId, u32)]) -> MemberRecord {
    let me = EntityId(member);
    let ticks = connected
        .iter()
        .find(|(id, _)| *id == me)
        .map_or(0, |(_, ticks)| *ticks);
    let player = state.units.iter().find(|unit| unit.id == me);
    let owned = state
        .units
        .iter()
        .filter(|unit| unit.id != me && unit.side == Side::Allied && unit.owner == Some(me));
    match player {
        Some(player) => MemberRecord::of(member, ticks, player, owned),
        None => MemberRecord {
            member,
            connected_ticks: ticks,
            damage_dealt: 0,
            damage_taken: 0,
            hits: 0,
            skill_uses: 0,
        },
    }
}

/// 한 멤버가 보는 보고서. `participated` 는 보상을 받을 자격이다.
fn view(
    report: &BattleReport,
    member: u64,
    participated: bool,
    party: PartyEndInfo,
) -> BattleReport {
    let me = EntityId(member);
    let mut state = report.state.clone();
    state.units.retain(|unit| match unit.side {
        Side::Hostile => true,
        _ => unit.owner == Some(me) || unit.id == me,
    });
    state.retain_tamed(|tamed| tamed.tamer == Some(me));
    let kept: HashSet<EntityId> = state.units.iter().map(|unit| unit.id).collect();
    let fled = state
        .units
        .iter()
        .find(|unit| unit.id == me)
        .is_some_and(|unit| unit.is_withdrawn())
        && matches!(state.outcome, Some(BattleOutcome::Victory(_)));
    let mut end = report.end.clone();
    end.unit_records
        .retain(|record| record.side == BattleSide::Hostile || kept.contains(&record.id));
    end.tamed = report
        .end
        .tamed
        .iter()
        .filter(|info| state.tamed().iter().any(|tamed| tamed.id == info.id))
        .cloned()
        .collect();
    end.party = Some(party);
    if fled {
        // 먼저 빠져나간 멤버: 이긴 싸움이어도 보상 없이 도주로 끝난다.
        state.outcome = Some(BattleOutcome::Fled);
        end.result = BattleResult::Fled;
    } else if participated {
        own_drops(&mut state, &mut end, me);
    } else {
        no_reward(&mut state.outcome, &mut end);
    }
    if let Some(BattleOutcome::Defeat(penalty)) = &mut state.outcome {
        penalty.injured_units.retain(|id| kept.contains(id));
    }
    if let BattleResult::Defeat { injured_units, .. } = &mut end.result {
        injured_units.retain(|id| kept.contains(id));
    }
    BattleReport { end, state }
}

/// 승리의 드롭을 이 멤버가 따로 굴린 몫으로 바꾼다 (경험치·골드는 그대로: 경험치는 훅이 나눈다).
fn own_drops(state: &mut BattleState, end: &mut BattleEndInfo, me: EntityId) {
    let drops: Vec<ItemId> = state
        .units
        .iter()
        .filter(|unit| unit.side == Side::Hostile && !unit.is_alive() && !unit.is_withdrawn())
        .flat_map(|unit| unit.bounty.drops_for(me).iter().cloned())
        .collect();
    if let Some(BattleOutcome::Victory(reward)) = &mut state.outcome {
        reward.drops.clone_from(&drops);
    }
    if let BattleResult::Victory { drops: shown, .. } = &mut end.result {
        *shown = drops;
    }
}

/// 승리의 보상을 비운다 (참가 조건을 못 채운 멤버).
fn no_reward(outcome: &mut Option<BattleOutcome>, end: &mut BattleEndInfo) {
    if let Some(BattleOutcome::Victory(reward)) = outcome {
        *reward = BattleReward {
            experience: 0,
            boss_experience: 0,
            gold: 0,
            drops: Vec::new(),
        };
    }
    if let BattleResult::Victory {
        experience,
        boss_experience,
        gold,
        drops,
    } = &mut end.result
    {
        *experience = 0;
        *boss_experience = 0;
        *gold = 0;
        drops.clear();
    }
}
