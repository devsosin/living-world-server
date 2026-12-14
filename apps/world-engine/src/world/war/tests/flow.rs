//! 전쟁 흐름: 재현, 따라잡기 동일, 기여 분기, 사람 없이 종결, 기한 휴전.

use living_world_domain::event::{EventOutcome, EventState, template};
use living_world_domain::faction::Diplomacy;
use living_world_protocol::{EventBody, WarOutcome, WarStatus};
use living_world_rules::war::MAX_PHASES;

use super::*;
use crate::world::faction::TICK_SECONDS;
use crate::world::war::constants::WAR_PHASE_HOURS;

fn final_outcome(state: &WorldState) -> Option<WarOutcome> {
    reports(state).last().and_then(|e| match &e.body {
        EventBody::WarReport { outcome, .. } => *outcome,
        _ => None,
    })
}

#[test]
fn all_phases_fit_inside_the_event_deadline() {
    let t = template("orc_border_conflict").unwrap();
    assert!(u64::from(MAX_PHASES) * WAR_PHASE_HOURS < t.duration_hours);
}

#[test]
fn the_same_seed_gives_the_identical_war_report_sequence() {
    let run = |seed| {
        let (mut state, _) = conflict_world(seed);
        advance(&mut state, 48);
        reports(&state)
    };
    let first = run(5);
    assert!(first.len() >= 2, "여러 단계로 진행돼야 한다");
    assert_eq!(first, run(5));
    assert_ne!(first, run(6), "시드가 다르면 병력 수치가 달라진다");
}

#[test]
fn catching_up_in_one_go_equals_stepping_in_real_time() {
    let (mut live, _) = conflict_world(2);
    for hour in 1..=48 {
        advance(&mut live, hour);
    }
    let (mut caught_up, _) = conflict_world(2);
    advance(&mut caught_up, 48);
    assert_eq!(log(&live), log(&caught_up));
    assert_eq!(live.politics.territories, caught_up.politics.territories);
    assert_eq!(live.politics.factions, caught_up.politics.factions);
}

#[test]
fn a_war_ends_by_itself_before_the_deadline_with_no_player_input() {
    let (mut state, id) = conflict_world(0);
    advance(&mut state, 48);
    let event = state.politics.event(&id).unwrap();
    assert!(event.state.is_terminal(), "{:?}", event.state);
    assert!(event.closed_at.unwrap() <= event.deadline);
    assert!(state.politics.wars.is_empty());
    assert!(
        state
            .jobs
            .entries()
            .iter()
            .all(|job| job.kind != JobKind::WarStage),
        "끝난 전쟁의 단계 예약이 남으면 안 된다"
    );
    let all = reports(&state);
    let phases: Vec<u32> = all
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::WarReport { phase, .. } => Some(*phase),
            _ => None,
        })
        .collect();
    assert_eq!(
        phases,
        (1..=u32::try_from(all.len()).unwrap()).collect::<Vec<_>>()
    );
    assert!(all.len() <= MAX_PHASES as usize);
    let Some(EventBody::WarReport { status, .. }) = all.last().map(|e| &e.body) else {
        panic!("war_report 가 없다");
    };
    assert_eq!(*status, WarStatus::Ended);
}

#[test]
fn without_help_the_orcs_win_and_with_full_help_the_defense_holds() {
    let (mut alone, alone_id) = conflict_world(1);
    advance(&mut alone, 48);
    assert_eq!(final_outcome(&alone), Some(WarOutcome::Occupied));
    assert_eq!(
        alone.politics.event(&alone_id).unwrap().outcome,
        Some(EventOutcome::Failure)
    );

    let (mut helped, helped_id) = conflict_world(1);
    help(&mut helped, 10);
    // 기여만으로는 사건이 닫히지 않는다: 전쟁 결과가 닫는다.
    assert_eq!(
        helped.politics.event(&helped_id).unwrap().state,
        EventState::Active
    );
    advance(&mut helped, 48);
    assert_eq!(final_outcome(&helped), Some(WarOutcome::DefenseHeld));
    assert_eq!(
        helped.politics.event(&helped_id).unwrap().outcome,
        Some(EventOutcome::Success)
    );
    assert_ne!(reports(&alone), reports(&helped));
}

#[test]
fn an_unfinished_war_ends_in_a_truce_at_the_event_deadline() {
    // 세력 틱을 켜 두고 시한을 앞당긴다: 틱이 시한 도달을 보면 전쟁을 휴전으로 끝낸다.
    let (mut state, id) = conflict_world(1);
    state
        .jobs
        .schedule(GameTime(START + TICK_SECONDS), JobKind::FactionTick);
    state.politics.event_mut(&id).unwrap().deadline = GameTime(START + 4 * HOUR);
    advance(&mut state, 6);
    let event = state.politics.event(&id).unwrap();
    assert_eq!(event.outcome, Some(EventOutcome::Expired));
    assert_eq!(final_outcome(&state), Some(WarOutcome::Truce));
    assert!(state.politics.wars.is_empty());
    assert_eq!(
        state
            .politics
            .faction(&orcs())
            .unwrap()
            .diplomacy_with(&kingdom()),
        Some(Diplomacy::Tension)
    );
    let north_woods = state.politics.territory(&north()).unwrap();
    assert_eq!(north_woods.controller, kingdom());
}
