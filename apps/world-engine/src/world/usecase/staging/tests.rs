use living_world_domain::EntityId;
use living_world_protocol::{EventBody, EventSeq, StateVersion};

use super::*;
use crate::world::repository::builtin_state;
use crate::world::roster::Personal;
use crate::world::usecase::emit::emit_world;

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

#[test]
fn an_applied_staging_is_broadcast_as_a_new_seq_without_touching_the_version() {
    let (mut state, seq) = state_with_event();
    let mut live = state.events.subscribe();
    let version = state.state_version;
    apply_in(
        &mut state,
        &proposal(seq, "국경에 붉은엄니 부족이 3일째 모였다."),
    )
    .unwrap();
    let update = live.try_recv().expect("라이브 구독자가 받는다");
    assert!(
        update.seq > seq,
        "seq 는 단조 증가한다: 같은 seq 를 다시 보내지 않는다"
    );
    assert_eq!(update.state_version, version);
    let EventBody::StagingUpdated { event_seq, staging } = update.body else {
        panic!("staging_updated 여야 한다");
    };
    assert_eq!(event_seq, seq);
    assert_eq!(staging.source, LineSource::Ai);
    // 같은 이벤트에 되풀이하면 거절되고 새 갱신은 나가지 않는다.
    let again = proposal(seq, "국경에 붉은엄니 부족이 3일째 있다.");
    assert_eq!(
        apply_in(&mut state, &again),
        Err(StagingReject::AlreadyStaged)
    );
    assert!(live.try_recv().is_err());
    // 재접속한 클라이언트는 `since` 로 같은 갱신을 받는다.
    assert!(
        state
            .events
            .since(seq)
            .iter()
            .any(|event| event.seq == update.seq)
    );
}

#[test]
fn rejected_stagings_broadcast_nothing() {
    let (mut state, seq) = state_with_event();
    let mut live = state.events.subscribe();
    assert!(apply_in(&mut state, &proposal(seq, "병사 900명이 모였다.")).is_err());
    assert!(live.try_recv().is_err());
}

#[test]
fn a_world_event_staging_reaches_every_characters_copy() {
    let mut state = builtin_state().unwrap();
    let mut other = builtin_state().unwrap();
    other.character.id = EntityId(state.character.id.0 + 1);
    assert!(state.admit(Personal::of(other), None));
    let text = "붉은엄니 부족이 3일째 국경에 모여 있다.";
    emit_world(&mut state, text, |_| EventBody::MoveCompleted {
        location: None,
        point: None,
    });
    let seq = state.events.last_seq();
    // 다른 캐릭터의 로그에 쌓인 사건이 달라 순번이 다를 수 있게 먼저 하나 더 남긴다.
    state.with_character(state.character.id.0 + 1, |state| {
        state.events.append(
            StateVersion(1),
            "다른 일".to_owned(),
            EventBody::MoveCompleted {
                location: None,
                point: None,
            },
        );
    });
    apply_in(
        &mut state,
        &proposal(seq, "국경에 붉은엄니 부족이 3일째 모여 긴장이 감돈다."),
    )
    .unwrap();
    for id in state.roster.ids().collect::<Vec<_>>() {
        state.with_character(id, |state| {
            let staged = state
                .events
                .since(EventSeq(0))
                .into_iter()
                .find(|event| event.text == text)
                .expect("사본이 있다");
            assert_eq!(staged.staging.unwrap().source, LineSource::Ai);
            assert!(matches!(
                state.events.since(EventSeq(0)).last().unwrap().body,
                EventBody::StagingUpdated { .. }
            ));
        });
    }
}
