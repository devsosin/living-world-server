//! 전쟁 단계 처리(`JobKind::WarStage`): 만기가 된 전쟁마다 `rules::war::step` 을 한 번 돌려 `war_report` 를 확정하고,
//! 끝났으면 사건을 종결한다. 사람 개입 없이도 (양측 기본 명령 `Hold`) 단계 상한·기한 안에 반드시 끝난다.

use living_world_domain::event::{EventState, WorldEvent};
use living_world_domain::ids::EventId;
use living_world_domain::time::GameTime;
use living_world_rules::random::SeededRandom;
use living_world_rules::war::{
    SideOrders, WarOrders, WarOutcome, WarReport, boost_percent, conclude, phase_seed, step,
};

use super::report::body;
use super::settle::{Shift, apply};
use super::state::WAR_PHASE_SECONDS;
use super::text::{Scene, line};
use crate::world::faction::close_by_war;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;
use crate::world::usecase::emit::emit_world;

/// 만기(`due`)가 된 전쟁의 단계를 모두 처리한다 (등록 순서). 같은 시각 작업이 여럿이어도 한 번 처리한 전쟁은
/// 만기가 앞으로 가므로 겹치지 않는다.
pub(in crate::world) fn run(state: &mut WorldState, due: GameTime) {
    let ready: Vec<EventId> = state
        .politics
        .wars
        .iter()
        .filter(|active| active.next_due <= due && !active.war.is_over())
        .map(|active| active.event.clone())
        .collect();
    for id in ready {
        advance(state, &id, due);
    }
}

/// 사건이 이미 끝났으면 전쟁 기록만 거둔다. 아니면 한 단계를 풀고 보고한다.
fn advance(state: &mut WorldState, id: &EventId, due: GameTime) {
    let Some(index) = state.politics.wars.iter().position(|a| &a.event == id) else {
        return;
    };
    let Some(event) = state
        .politics
        .event(id)
        .filter(|event| event.state == EventState::Active)
        .cloned()
    else {
        state.politics.wars.remove(index);
        return;
    };
    let current = state.politics.wars[index].war.clone();
    // 플레이어 기여(진행도)는 방어측 전력 보정이다. 양측 기본 명령은 Hold.
    let orders = WarOrders {
        attacker: SideOrders::default(),
        defender: SideOrders {
            boost_percent: boost_percent(event.progress, event.goal),
            ..SideOrders::default()
        },
    };
    let mut rng = SeededRandom::new(phase_seed(state.world_seed, &id.0, current.phase + 1));
    let (next, report) = step(&current, &orders, &mut rng);
    let next_due = GameTime(due.0 + WAR_PHASE_SECONDS);
    let active = &mut state.politics.wars[index];
    active.war = next;
    active.next_due = next_due;
    announce(state, &event, &report, current.front);
    match report.outcome {
        Some(result) => close_by_war(state, id, result, due),
        None => state.jobs.schedule(next_due, JobKind::WarStage),
    }
}

/// 사건이 기한 등으로 끝날 때 전쟁을 거둔다: 아직 진행 중이면 전투 없이 `result` 로 끝맺고 마지막 보고를 낸다.
/// 결과를 세력·영토에 반영하고 통제권이 바뀌었으면 알려 준다. 전쟁 기록이 없으면 영토 효과만 낸다.
pub(in crate::world) fn finish(
    state: &mut WorldState,
    event: &WorldEvent,
    result: WarOutcome,
) -> Option<Shift> {
    let index = state
        .politics
        .wars
        .iter()
        .position(|active| active.event == event.id);
    let war = index.map(|index| state.politics.wars.remove(index).war);
    let war = war.map(|war| {
        if war.is_over() {
            return war;
        }
        let (ended, report) = conclude(&war, result);
        announce(state, event, &report, war.front);
        ended
    });
    apply(&mut state.politics, event, result, war.as_ref())
}

/// 단계 보고를 확정한다 (이름을 못 찾으면 말없이 건너뛴다: 정적 월드에는 늘 있다).
fn announce(state: &mut WorldState, event: &WorldEvent, report: &WarReport, previous_front: i64) {
    let (Some(attacker), Some(defender)) = (
        event
            .factions
            .first()
            .and_then(|id| state.politics.faction(id)),
        event
            .factions
            .get(1)
            .and_then(|id| state.politics.faction(id)),
    ) else {
        return;
    };
    let Some(region) = state.map.regions.iter().find(|r| r.id == event.region) else {
        return;
    };
    let scene = Scene {
        attacker,
        defender,
        region,
    };
    let text = line(&scene, report, previous_front);
    emit_world(state, &text, |_| body(&event.id, report));
}
