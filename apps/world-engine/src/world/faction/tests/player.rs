//! 플레이어 개입이 오크 연쇄의 결과를 가른다: 개입 없음 / 보급만 / 토벌만 / 국경전 방어.

use living_world_domain::EntityId;
use living_world_domain::event::{EventOutcome, EventState};
use living_world_domain::ids::{EventId, FactionId, LocationId, RegionId};
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{EventBody, WarStatus};

use super::*;
use crate::world::faction::{contribute_event, hunt};
use crate::world::scheduler::JobKind;

/// `template` 사건이 열릴 때까지 틱을 돌린다. (열린 사건 ID, 마지막으로 돌린 틱의 게임 시각)
fn until_active(state: &mut WorldState, template: &str) -> (EventId, GameTime) {
    for n in 1..=80 {
        let now = GameTime(START + n * TICK_SECONDS);
        tick(state, now);
        let open = state
            .politics
            .events
            .iter()
            .find(|e| e.template.0 == template && e.state == EventState::Active);
        if let Some(event) = open {
            return (event.id.clone(), now);
        }
    }
    panic!("{template} 사건이 열리지 않았다");
}

fn stand_at(state: &mut WorldState, location: &str) {
    state.character.position = Position::AtNode {
        location: LocationId::new(location),
    };
}

fn started(state: &WorldState, template: &str) -> bool {
    logged(state).iter().any(
        |e| matches!(&e.body, EventBody::WorldEventStarted { event } if event.template == template),
    )
}

fn outcome_of(state: &WorldState, id: &EventId) -> Option<EventOutcome> {
    state.politics.event(id).and_then(|e| e.outcome)
}

#[test]
fn supplying_food_ends_the_orc_chain_at_the_first_step() {
    let mut state = world();
    let (id, now) = until_active(&mut state, "orc_food_shortage");
    stand_at(&mut state, "gray_gorge");
    state.character.food = 1_000;
    for _ in 0..4 {
        let _ = contribute_event(&mut state, now, &id, None, Some(100));
    }
    assert_eq!(outcome_of(&state, &id), Some(EventOutcome::Success));
    run_ticks_from(&mut state, 60);
    assert!(!started(&state, "orc_scout_party"));
}

#[test]
fn hunting_the_scouts_ends_the_chain_before_the_attack() {
    let mut state = world();
    let (id, now) = until_active(&mut state, "orc_scout_party");
    stand_at(&mut state, "gray_gorge");
    hunt(&mut state, now);
    hunt(&mut state, now);
    assert_eq!(outcome_of(&state, &id), Some(EventOutcome::Success));
    let mine = state
        .politics
        .event(&id)
        .unwrap()
        .contributed_by(state.character.id);
    assert_eq!(mine, 2);
    run_ticks_from(&mut state, 60);
    assert!(!started(&state, "orc_guard_attack"));
}

#[test]
fn hunting_at_the_border_war_boosts_the_defense_but_the_war_decides() {
    let mut state = world();
    let (id, now) = until_active(&mut state, "orc_border_conflict");
    stand_at(&mut state, "north_forest");
    for _ in 0..10 {
        hunt(&mut state, now);
    }
    // 기여만으로는 사건이 닫히지 않는다 (전쟁 결과가 닫는다).
    assert_eq!(outcome_of(&state, &id), None);
    assert_eq!(state.politics.wars.len(), 1);
    tick(&mut state, GameTime(now.0 + 48 * 3600));
    assert_eq!(outcome_of(&state, &id), Some(EventOutcome::Success));
    let north = state
        .politics
        .territory(&RegionId::new("north_woods"))
        .unwrap();
    assert_eq!(north.controller, FactionId::new("arden_kingdom"));
    let ended = logged(&state).into_iter().find(|e| {
        matches!(
            e.body,
            EventBody::WarReport {
                status: WarStatus::Ended,
                ..
            }
        )
    });
    assert!(ended.unwrap().text.contains("지켜 냈다"));
}

#[test]
fn a_hunt_outside_the_event_region_counts_for_nothing() {
    let mut state = world();
    let (id, now) = until_active(&mut state, "orc_scout_party");
    stand_at(&mut state, "gate");
    hunt(&mut state, now);
    assert_eq!(
        state
            .politics
            .event(&id)
            .unwrap()
            .contributed_by(EntityId(1)),
        0
    );
    assert_eq!(state.politics.event(&id).unwrap().progress, 0);
}

/// 지금 상태에서 틱 `count` 번을 더 돌린다 (마지막 틱 시각부터 이어서).
fn run_ticks_from(state: &mut WorldState, count: u64) {
    let last = state
        .jobs
        .entries()
        .iter()
        .filter(|job| job.kind == JobKind::FactionTick)
        .map(|job| job.due.0)
        .min()
        .unwrap();
    for n in 0..count {
        tick(state, GameTime(last + n * TICK_SECONDS));
    }
}
