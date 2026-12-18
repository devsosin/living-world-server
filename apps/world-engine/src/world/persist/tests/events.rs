//! 캐릭터별 이벤트 기록 (SRV-516): 월드 사건은 모든 캐릭터의 기록에 남고, 저장·재시작·따라잡기·끊긴 전투의 종결이 캐릭터마다 이뤄진다.

use std::collections::BTreeMap;
use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::time::GameTime;
use living_world_protocol::{CatchUpReason, EventBody, EventSeq, WorldEvent};
use living_world_storage::{MemoryStorage, WorldStorage};

use super::{NOW, base, changed, interrupted_battle};
use crate::boot::persisted;
use crate::clock::{Clock, ManualTime, ScaledClock};
use crate::world::DEV_WORLD_ID;
use crate::world::persist::{Persister, doc::capture, open};
use crate::world::roster::Personal;
use crate::world::types::WorldState;
use crate::world::usecase::emit::{emit, emit_world};

const OTHER: u64 = 2_000_001;

/// 캐릭터 두 명인 월드 (기본 캐릭터가 먼저).
fn two_characters() -> WorldState {
    let mut state = changed();
    let mut other = base();
    other.character.id = EntityId(OTHER);
    assert!(state.admit(Personal::of(other), None));
    state
}

fn moved() -> EventBody {
    EventBody::MoveCompleted {
        location: None,
        point: None,
    }
}

/// 캐릭터 `id` 의 기록 전체.
fn log_of(state: &mut WorldState, id: u64) -> Vec<WorldEvent> {
    state
        .with_character(id, |state| state.events.since(EventSeq(0)))
        .unwrap()
}

#[test]
fn a_world_event_lands_in_every_characters_log_with_its_own_seq() {
    let mut state = two_characters();
    let primary = state.roster.primary();
    state.with_character(OTHER, |state| emit(state, "개인".to_owned(), moved()));
    emit_world(&mut state, "세력 소식", |_| moved());

    // 활성은 그대로이고, 캐릭터마다 자기 순번이다.
    assert_eq!(state.roster.active(), primary);
    let mine = log_of(&mut state, primary);
    let theirs = log_of(&mut state, OTHER);
    assert_eq!(
        mine.iter()
            .map(|e| (e.seq.0, e.text.as_str()))
            .collect::<Vec<_>>(),
        [(1, "도착"), (2, "세력 소식")]
    );
    assert_eq!(
        theirs
            .iter()
            .map(|e| (e.seq.0, e.text.as_str()))
            .collect::<Vec<_>>(),
        [(1, "개인"), (2, "세력 소식")]
    );
}

#[tokio::test]
async fn every_characters_events_are_saved_and_restored() {
    let mut state = two_characters();
    let primary = state.roster.primary();
    state.with_character(OTHER, |state| emit(state, "개인".to_owned(), moved()));
    emit_world(&mut state, "세력 소식", |_| moved());

    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let clock: Arc<dyn Clock> = Arc::new(ScaledClock::new(
        Arc::new(ManualTime::new()),
        GameTime(5_000),
        6.0,
    ));
    let persister = Persister::spawn(
        DEV_WORLD_ID.to_owned(),
        Arc::clone(&storage),
        clock,
        BTreeMap::new(),
    );
    persister.record(&state);
    persister.close().await;

    let mut opened = open(&storage, DEV_WORLD_ID, base()).await.unwrap().state;
    for id in [primary, OTHER] {
        assert_eq!(log_of(&mut opened, id), log_of(&mut state, id));
    }
    assert_eq!(opened.event_marks(), state.event_marks());
    // 이어 쓰는 이벤트는 캐릭터마다 자기 마지막 순번 다음이다.
    let next = opened
        .with_character(OTHER, |state| {
            emit(state, "다음".to_owned(), moved());
            state.events.last_seq()
        })
        .unwrap();
    assert_eq!(next, EventSeq(3));
}

#[tokio::test]
async fn a_restart_finishes_a_non_primary_characters_battle_and_summarizes_for_everyone() {
    let mut state = two_characters();
    state.with_character(OTHER, interrupted_battle);
    let saved = capture(&state, NOW).unwrap();
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    storage.commit(DEV_WORLD_ID, &[], &saved).await.unwrap();

    let app = persisted(
        Arc::clone(&storage),
        Arc::new(ManualTime::new()),
        6.0,
        Some(7),
    )
    .await
    .unwrap();
    let (primary_summary, other_battle, other_ended, other_summary) = app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|world| {
            let summary = |events: &[WorldEvent]| {
                events
                    .iter()
                    .any(|event| matches!(&event.body, EventBody::CatchUpCompleted(s) if s.reason == CatchUpReason::Restart))
            };
            let primary = world.events.since(EventSeq(0));
            let (battle, other) = world
                .with_character(OTHER, |world| (world.battle, world.events.since(EventSeq(0))))
                .unwrap();
            let ended = other
                .iter()
                .any(|event| matches!(event.body, EventBody::BattleEnded(_)));
            (summary(&primary), battle, ended, summary(&other))
        })
        .await
        .unwrap();
    // 끊긴 전투는 그 캐릭터의 것으로 끝나고, 재시작 요약은 요약할 일이 있는 캐릭터마다 남는다.
    assert_eq!(other_battle, None);
    assert!(other_ended);
    assert!(other_summary);
    assert!(!primary_summary);

    // 그 캐릭터의 새 기록이 저장소에도 쓰였다.
    app.close_persistence().await;
    let stored = storage
        .recent_events(DEV_WORLD_ID, OTHER, 50)
        .await
        .unwrap();
    assert!(
        stored
            .iter()
            .any(|event| matches!(event.body, EventBody::BattleEnded(_)))
    );
}
