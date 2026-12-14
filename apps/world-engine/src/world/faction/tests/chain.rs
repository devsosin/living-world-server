//! 플레이어 없이 오크 분쟁이 생성·진행·종결까지 간다.

use living_world_domain::event::EventState;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_protocol::{EventBody, WarOutcome};

use super::*;

#[test]
fn an_unattended_orc_conflict_runs_to_an_end() {
    let mut state = world();
    run_ticks(&mut state, 60);
    let templates: Vec<_> = state
        .politics
        .events
        .iter()
        .map(|e| e.template.0.as_str())
        .collect();
    let started_templates: Vec<String> = logged(&state)
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::WorldEventStarted { event } => Some(event.template.clone()),
            _ => None,
        })
        .collect();
    assert!(
        started_templates.iter().any(|t| t == "orc_food_shortage"),
        "{started_templates:?}"
    );
    // 연쇄가 이어졌다면 최종 국경전까지 가서 끝나거나, 중간에 세력 보급으로 풀렸다. 어느 쪽이든 끝난 사건이 있다.
    let finished = state
        .politics
        .events
        .iter()
        .filter(|e| e.state.is_terminal())
        .count();
    assert!(finished >= 1, "{templates:?}");
    assert!(
        state
            .politics
            .events
            .iter()
            .all(|e| e.state != EventState::Proposed)
    );
}

#[test]
fn the_whole_orc_chain_runs_into_a_border_war_that_ends_on_its_own() {
    let mut state = world();
    run_ticks(&mut state, 24); // 첫 국경전이 끝난 직후까지
    let started: Vec<String> = logged(&state)
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::WorldEventStarted { event } if event.template.starts_with("orc_") => {
                Some(event.template.clone())
            }
            _ => None,
        })
        .collect();
    // 각 단계가 처음 열린 순서가 연쇄의 순서다 (식량난은 연쇄 도중에도 다시 열릴 수 있다).
    let mut first_seen: Vec<String> = Vec::new();
    for template in started {
        if !first_seen.contains(&template) {
            first_seen.push(template);
        }
    }
    assert_eq!(
        first_seen,
        [
            "orc_food_shortage",
            "orc_scout_party",
            "orc_guard_attack",
            "orc_border_pressure",
            "orc_border_conflict"
        ]
    );
    // 국경전은 사람 없이 종결되고, 통제권은 전쟁 결과를 따른다 (점령일 때만 넘어간다).
    let ended: Vec<WarOutcome> = logged(&state)
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::WarReport {
                outcome: Some(outcome),
                ..
            } => Some(*outcome),
            _ => None,
        })
        .collect();
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert!(state.politics.wars.is_empty());
    let north = state
        .politics
        .territory(&RegionId::new("north_woods"))
        .unwrap();
    let occupied = ended[0] == WarOutcome::Occupied;
    assert_eq!(
        north.controller,
        FactionId::new(if occupied {
            "redfang_orcs"
        } else {
            "arden_kingdom"
        })
    );
    let shifts = kinds(&state).iter().filter(|k| **k == "territory").count();
    assert_eq!(shifts, usize::from(occupied));
}

#[test]
fn every_resolved_line_is_korean_news_text() {
    let mut state = world();
    run_ticks(&mut state, 80);
    for event in logged(&state) {
        assert!(event.text.ends_with('.'), "{}", event.text);
        assert!(
            event.text.chars().any(|c| ('가'..='힣').contains(&c)),
            "{}",
            event.text
        );
        assert!(!event.text.contains('{'), "{}", event.text);
    }
}
