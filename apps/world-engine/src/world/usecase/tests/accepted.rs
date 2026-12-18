use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, IdempotencyKey, StateVersion,
};

use crate::clock::FrozenClock;
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::usecase::act;

fn request(key: &str, version: u64) -> ActionRequest {
    ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some("north_forest".into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(version),
        idempotency_key: IdempotencyKey(key.into()),
    }
}

fn store() -> WorldStore {
    WorldStore::spawn(builtin_state().unwrap())
}

#[tokio::test]
async fn accepted_move_appends_event_with_seq_and_version() {
    let store = store();
    let clock = Arc::new(FrozenClock::new(GameTime(1000)));
    let accepted = act(&store, clock, request("a", 1)).await.unwrap();
    assert_eq!(accepted.state_version, StateVersion(2));
    // 성문-숲 10 km: 도로 4 km/h 로 게임 2.5 시간 = 실제 25 분 (6배속).
    assert_eq!(accepted.real_duration_seconds, 1500);
    let events = store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].seq, EventSeq(1));
    assert_eq!(events[0].state_version, StateVersion(2));
    assert!(matches!(events[0].body, EventBody::MoveStarted { .. }));
    // 이동 시작은 플레이 로그에 줄을 남기지 않는다 (빈 `text`).
    assert!(events[0].text.is_empty());
}

#[tokio::test]
async fn concurrent_requests_with_one_version_commit_once() {
    let store = store();
    let clock = Arc::new(FrozenClock::new(GameTime(1000)));
    let tasks: Vec<_> = (0..20)
        .map(|n| {
            let (store, clock) = (store.clone(), clock.clone());
            tokio::spawn(async move { act(&store, clock, request(&format!("k{n}"), 1)).await })
        })
        .collect();
    let mut accepted = 0;
    for task in tasks {
        match task.await.unwrap() {
            Ok(_) => accepted += 1,
            Err(WorldError::Rejected(error)) => {
                assert_eq!(error.code, ErrorCode::StaleStateVersion);
            }
            Err(other) => panic!("예상 밖 오류: {other}"),
        }
    }
    assert_eq!(accepted, 1);
    let version = store.run(|state| state.state_version).await.unwrap();
    assert_eq!(version, StateVersion(2));
}
