//! 전투 결과를 월드에 반영한다 (`battle_ended` 와 같은 액터 작업 안): 유닛 상태, 승리 보상,
//! 패배 처리, 포획 개체 편입. 같은 전투 ID 의 보상·같은 개체의 지급은 장부가 한 번만 낸다.

mod defeat;
mod monsters;
mod morale;
pub(super) mod reward;
mod roster;
mod service;
mod tamed;

use living_world_rules::battle::BattleOutcome;

use super::{leadership, skills};
use crate::battle::BattleReport;
use crate::world::types::WorldState;

pub(super) use reward::{Share, player_share};

/// 종료 훅: 조우를 비우고, 전투 중 입은 피해를 반영한 뒤 결과별로 처리한다.
/// 위치는 전투 전 그대로다 (도주·무승부·승리), 패배만 성문으로 후송된다.
pub(super) fn apply(state: &mut WorldState, report: &BattleReport) {
    let foe = leadership::Foe::of(state);
    state.encounter = None;
    roster::sync(state, report);
    let mut payout = None;
    // 규칙이 판정을 내지 못하고 끝난 전투(`outcome` 없음)는 보상 없는 무승부다.
    match &report.state.outcome {
        Some(outcome @ BattleOutcome::Victory(_)) => {
            payout = reward::claim(state, report, outcome);
        }
        Some(BattleOutcome::Defeat(penalty)) => defeat::apply(state, penalty),
        Some(BattleOutcome::Fled | BattleOutcome::Draw) | None => {}
    }
    // 포획 몬스터 경험치·레벨·유대감 (승리 정산 직후, 전투 ID 당 한 번).
    monsters::settle(state, report, payout.as_ref().map(|share| share.monster));
    morale::settle(state, report, payout.is_some());
    leadership::settle(state, report, foe);
    service::settle(state, report, payout.is_some());
    tamed::settle(state, report);
    // 전투에서 쌓은 사용·적중이 스킬 숙련·무기 숙련·새 스킬 발견이 된다 (한 번의 상태 변경).
    skills::after_battle(state, report);
}
