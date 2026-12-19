//! 공동 전투의 결과를 멤버별로 가른다: 멤버는 자기 유닛(캐릭터·소유한 부대 유닛·포획한 개체)과 적의 기록만 받는다.
//! 한 전투 상태와 종료 정보에서 멤버마다 `BattleReport` 를 만들어 월드의 종료 훅이 자기 캐릭터 몫만 반영하게 한다 (D-188).

use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_protocol::{BattleEndInfo, BattleResult, BattleSide};
use living_world_rules::battle::{BattleOutcome, BattleReward, Side};

use super::types::BattleReport;

/// `members` 의 멤버마다 자기 몫의 보고서 (멤버 순서). 멤버가 하나면 보고서를 그대로 쓴다 (단독 전투와 같은 길).
/// 승리 보상은 아직 조우를 만난 쪽(첫 멤버)에게만 간다: 나누는 규칙은 보상 분배(D-189)가 맡는다.
pub(super) fn member_reports(report: &BattleReport, members: &[u64]) -> Vec<(u64, BattleReport)> {
    if let [only] = members {
        return vec![(*only, report.clone())];
    }
    members
        .iter()
        .enumerate()
        .map(|(index, &member)| (member, view(report, member, index == 0)))
        .collect()
}

/// 한 멤버가 보는 보고서.
fn view(report: &BattleReport, member: u64, rewarded: bool) -> BattleReport {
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
    if fled {
        // 먼저 빠져나간 멤버: 이긴 싸움이어도 보상 없이 도주로 끝난다.
        state.outcome = Some(BattleOutcome::Fled);
        end.result = BattleResult::Fled;
    } else if !rewarded {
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

/// 승리의 보상을 비운다 (보상을 받지 않는 멤버).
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
