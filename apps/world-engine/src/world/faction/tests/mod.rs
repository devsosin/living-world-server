//! 세력 틱: 플레이어 없이 상태가 변하고 이벤트가 쌓이는지, 재현되는지, 검증 실패 제안이 거절되는지.

mod ai_chief;
mod chain;
mod commit;
mod player;
mod scenario;
mod ticking;

use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, EventSeq, WorldEvent};

use super::TICK_SECONDS;
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::settle::settle_due;

/// 월드 시작 시각 (정적 월드의 `start_time`).
pub(super) const START: u64 = 63_189_600;

pub(super) fn world() -> WorldState {
    builtin_state().unwrap()
}

/// 게임 시각 `now` 까지 만기가 된 작업(세력 틱·전쟁 단계)을 스케줄러와 같은 길로 처리한다.
pub(super) fn tick(state: &mut WorldState, now: GameTime) {
    settle_due(state, now);
}

/// 틱 `count` 번을 정해진 시각에 돌린다 (게임 6시간 간격).
pub(super) fn run_ticks(state: &mut WorldState, count: u64) {
    for n in 1..=count {
        tick(state, GameTime(START + n * TICK_SECONDS));
    }
}

pub(super) fn logged(state: &WorldState) -> Vec<WorldEvent> {
    state.events.since(EventSeq(0))
}

pub(super) fn kinds(state: &WorldState) -> Vec<&'static str> {
    logged(state)
        .iter()
        .map(|event| match event.body {
            EventBody::WorldEventStarted { .. } => "started",
            EventBody::WorldEventUpdated { .. } => "updated",
            EventBody::WorldEventResolved { .. } => "resolved",
            EventBody::TerritoryChanged { .. } => "territory",
            _ => "other",
        })
        .collect()
}
