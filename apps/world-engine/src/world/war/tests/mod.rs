//! 국경전 시험: 같은 시드 재현, 기여 분기, 사람 없이 종결, 영토 반영, 보고 계약, 영속.

mod effects;
mod flow;
mod report;

use living_world_domain::event::template;
use living_world_domain::ids::{EventId, FactionId, LocationId, RegionId};
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{EventBody, EventSeq, WorldEvent};

use crate::world::faction::hunt;
use crate::world::faction::lifecycle::start as start_event;
use crate::world::repository::builtin_state;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;
use crate::world::usecase::settle::settle_due;

/// 월드 시작 시각 (정적 월드의 `start_time`).
pub(in crate::world) const START: u64 = 63_189_600;
pub(in crate::world) const HOUR: u64 = 3_600;

pub(in crate::world) fn orcs() -> FactionId {
    FactionId::new("redfang_orcs")
}

pub(in crate::world) fn kingdom() -> FactionId {
    FactionId::new("arden_kingdom")
}

pub(in crate::world) fn north() -> RegionId {
    RegionId::new("north_woods")
}

/// 국경전이 막 시작된 월드 (악화 4 = 막지 못한 앞 단계 넷, 오크 연쇄 끝 사건과 같다): 세력 틱은 꺼 두어 전쟁만 돌아간다.
pub(in crate::world) fn conflict_world(world_seed: u64) -> (WorldState, EventId) {
    let mut state = builtin_state().unwrap();
    state.world_seed = world_seed;
    // 시작 병력 400 이 아니라 연쇄가 국경전에 이를 무렵(굶주림으로 줄어든) 오크 병력.
    state
        .politics
        .faction_mut(&orcs())
        .unwrap()
        .resources
        .troops = 330;
    state.jobs.cancel(JobKind::FactionTick);
    let id = start_event(
        &mut state,
        template("orc_border_conflict").unwrap(),
        north(),
        vec![orcs(), kingdom()],
        None,
        4,
        GameTime(START),
    )
    .unwrap();
    (state, id)
}

/// 시작 뒤 `hours` 게임시간까지 만기 작업을 처리한다.
pub(in crate::world) fn advance(state: &mut WorldState, hours: u64) {
    settle_due(state, GameTime(START + hours * HOUR));
}

pub(in crate::world) fn log(state: &WorldState) -> Vec<WorldEvent> {
    state.events.since(EventSeq(0))
}

pub(in crate::world) fn reports(state: &WorldState) -> Vec<WorldEvent> {
    log(state)
        .into_iter()
        .filter(|e| matches!(e.body, EventBody::WarReport { .. }))
        .collect()
}

/// 플레이어가 사건 지역에서 `times` 번 토벌한다 (사건 진행도 = 40 × 번). 목표(400)는 10 번.
pub(in crate::world) fn help(state: &mut WorldState, times: u32) {
    state.character.position = Position::AtNode {
        location: LocationId::new("north_forest"),
    };
    for _ in 0..times {
        hunt(state, GameTime(START + 1));
    }
}
