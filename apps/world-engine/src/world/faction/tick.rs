//! 세력 틱 (게임 6시간마다): 경제 → Chief 결정(제안 → 검증 → 확정) → 사건 정산·후속 → 새 사건 → 정리.
//! 시각은 예약 만기(`due`)를 쓴다: 따라잡기로 한꺼번에 처리해도 실시간으로 처리한 것과 같은 결과다.

use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::StateVersion;
use living_world_rules::chief::{ChiefAction, SupplyKind};

use super::constants::TICK_HOURS;
use super::decision::{commit, policy};
use super::economy;
use super::lifecycle::{assist, prune, settle_all, spawn};
use super::news;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

const SECONDS_PER_HOUR: u64 = 3600;

/// 틱 주기 (게임 초).
pub const TICK_SECONDS: u64 = TICK_HOURS * SECONDS_PER_HOUR;

/// 세력 틱 한 번을 처리하고 다음 틱을 예약한다. 세력 상태가 바뀌므로 `state_version` 이 한 번 오른다.
pub(in crate::world) fn run(state: &mut WorldState, due: GameTime) {
    state
        .jobs
        .schedule(GameTime(due.0 + TICK_SECONDS), JobKind::FactionTick);
    economy::run(&mut state.politics);
    chief_round(state, due);
    settle_all(state, due);
    spawn(state, due);
    prune(&mut state.politics);
    state.state_version = StateVersion(state.state_version.0 + 1);
}

/// 세력마다(정해진 순서) 정책이 고른 행동을 확정한다.
fn chief_round(state: &mut WorldState, now: GameTime) {
    let ids: Vec<FactionId> = state
        .politics
        .factions
        .iter()
        .map(|f| f.id.clone())
        .collect();
    for id in ids {
        let Some(decision) = policy(&mut state.politics, &state.map.regions, &id) else {
            continue;
        };
        match commit(
            &mut state.politics,
            &state.map.regions,
            &id,
            &decision.action,
        ) {
            Ok(effect) => {
                news::announce(state, &id, &decision.action);
                if matches!(
                    decision.action,
                    ChiefAction::Supply {
                        kind: SupplyKind::Food
                    }
                ) {
                    assist(state, &id, effect.food_gain, now);
                }
            }
            Err(error) => tracing::warn!(faction = %id.0, %error, "Chief 결정을 확정하지 못했다"),
        }
    }
}
