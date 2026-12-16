use living_world_protocol::{EventBody, EventSeq, StateVersion};

use super::*;
use crate::world::repository::builtin_state;

fn state_with_event() -> (WorldState, EventSeq) {
    let mut state = builtin_state().unwrap();
    state.events.append(
        StateVersion(1),
        "붉은엄니 부족이 3일째 국경에 모여 있다.".to_owned(),
        EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    );
    let seq = state.events.last_seq();
    (state, seq)
}

fn proposal(seq: EventSeq, text: &str) -> StagingProposal {
    StagingProposal {
        event_seq: seq,
        text: text.to_owned(),
    }
}

#[test]
fn a_valid_staging_replaces_only_the_staging_never_the_facts() {
    let (mut state, seq) = state_with_event();
    let before = state.events.get(seq).unwrap().clone();
    let version = state.state_version;
    apply_in(
        &mut state,
        &proposal(seq, "국경에 붉은엄니 부족이 3일째 모여 긴장이 감돈다."),
    )
    .unwrap();
    let after = state.events.get(seq).unwrap();
    assert_eq!(after.staging.as_ref().unwrap().source, LineSource::Ai);
    assert_eq!(
        (after.text.clone(), after.body.clone()),
        (before.text, before.body)
    );
    assert_eq!(
        state.state_version, version,
        "서술은 상태 버전을 올리지 않는다"
    );
}

#[test]
fn invented_facts_unknown_events_and_a_second_staging_are_rejected_and_counted() {
    let (mut state, seq) = state_with_event();
    let invented = proposal(seq, "병사 900명이 모여 있다.");
    assert_eq!(
        apply_in(&mut state, &invented),
        Err(StagingReject::InvalidText)
    );
    assert_eq!(
        apply_in(&mut state, &proposal(EventSeq(999), "문장")),
        Err(StagingReject::UnknownEvent)
    );
    assert_eq!(
        state
            .events
            .get(seq)
            .unwrap()
            .staging
            .as_ref()
            .unwrap()
            .source,
        LineSource::Template
    );
    apply_in(&mut state, &proposal(seq, "부족이 3일째 모여 있다.")).unwrap();
    assert_eq!(
        apply_in(&mut state, &proposal(seq, "부족이 3일째 모여 있었다.")),
        Err(StagingReject::AlreadyStaged)
    );
    assert_eq!(
        state
            .events
            .get(seq)
            .unwrap()
            .staging
            .as_ref()
            .unwrap()
            .text,
        "부족이 3일째 모여 있다."
    );
    assert_eq!(
        state.ai.status().by_layer[&AiLayer::Individual].fallbacks,
        3
    );
}
