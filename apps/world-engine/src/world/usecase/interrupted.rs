//! 재시작으로 끊긴 전투의 종결 (D-018): 저장된 전투 ID·시드와 멈춰 있던 월드 상태에서 같은 전투를
//! 자동 조종으로 틱 0 부터 끝까지 다시 돌리고, 접속 중 종료와 같은 길로 결과(보상·패널티)를 확정한다.

use living_world_domain::time::GameTime;
use living_world_protocol::{BattleEndInfo, BattleResult};
use living_world_rules::battle::{BattleCommand, BattleState, replay};

use super::battle::conclude;
use super::engage::setup::rebuild;
use super::outcome;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 종결한 전투의 요약 (로그·시계 보정용).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptedReport {
    /// 다시 돌린 틱 수.
    pub ticks: u32,
}

/// 끊긴 전투가 있는 캐릭터마다 끝까지 돌려 `now`(전투가 멈춘 게임 시각) 기준으로 확정한다. 하나도 없으면 `None`.
/// 틱 수는 모든 캐릭터의 합이다. 설정을 다시 만들 수 없는 전투(조우 없음 등)는 보상 없이 해제만 한다.
pub fn resolve_interrupted(state: &mut WorldState, now: GameTime) -> Option<InterruptedReport> {
    let mut total: Option<u32> = None;
    state.for_each_character(|state| {
        if let Some(report) = resolve_active(state, now) {
            total = Some(total.unwrap_or(0).saturating_add(report.ticks));
        }
    });
    total.map(|ticks| InterruptedReport { ticks })
}

/// 활성 캐릭터의 끊긴 전투를 끝까지 돌려 확정한다.
fn resolve_active(state: &mut WorldState, now: GameTime) -> Option<InterruptedReport> {
    let battle_id = state.battle?;
    let Some(setup) = rebuild(state) else {
        state.battle = None;
        state.battle_seed = None;
        return None;
    };
    let log = [(1, BattleCommand::Autopilot { on: true })];
    let (final_state, ticks) = match replay(setup, &log) {
        Ok(done) => done,
        Err(error) => {
            tracing::error!(%error, "끊긴 전투를 다시 돌리지 못했다: 보상 없이 해제한다");
            state.battle = None;
            state.battle_seed = None;
            return None;
        }
    };
    let end = ticks
        .last()
        .and_then(|last| BattleEndInfo::from_tick(final_state.battle_id, last, final_state.tamed()))
        .unwrap_or_else(|| draw(battle_id, &final_state));
    let report = BattleReport {
        end: end.clone(),
        state: final_state,
    };
    let count = u32::try_from(ticks.len()).unwrap_or(u32::MAX);
    conclude(state, now, end, |world| outcome::apply(world, &report));
    Some(InterruptedReport { ticks: count })
}

fn draw(battle_id: living_world_protocol::BattleId, state: &BattleState) -> BattleEndInfo {
    BattleEndInfo {
        battle_id,
        tick: state.tick,
        result: BattleResult::Draw,
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
        party: None,
    }
}
