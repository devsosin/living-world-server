//! 스케줄러 태스크: tokio 가상 시간(`start_paused`)과 수동 시계로, 실제 대기 없이 돈다.

use std::sync::Arc;
use std::time::Duration;

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, ActionRequest, IdempotencyKey, StateVersion};
use tokio::time::sleep;

use super::*;
use crate::clock::{ManualTime, ScaledClock};
use crate::world::repository::builtin_state;
use crate::world::usecase;

#[test]
fn wait_is_game_seconds_over_scale() {
    let now = ClockReading {
        game_time: GameTime(100),
        time_scale: 6.0,
        server_time_ms: 0,
    };
    assert_eq!(real_wait(GameTime(1900), now), Duration::from_secs(300));
    let stuck = ClockReading {
        time_scale: 0.0,
        ..now
    };
    assert_eq!(real_wait(GameTime(1900), stuck), IDLE_RECHECK);
}

#[tokio::test(start_paused = true)]
async fn scheduler_submits_arrival_without_any_request() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), 6.0));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 0)
        .await
        .unwrap();
    spawn(store.clone(), clock.clone());
    let request = ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: None,
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    };
    let request = ActionRequest {
        target_id: Some("north_forest".into()),
        ..request
    };
    usecase::act(&store, clock, request).await.unwrap();
    time.advance_seconds(1500);
    // 가상 시간이 스케줄러의 만기(1500 초)를 지나가게 한다.
    sleep(Duration::from_secs(1501)).await;
    let position = store
        .run(|state| state.character.position.clone())
        .await
        .unwrap();
    assert!(matches!(position, Position::AtNode { .. }));
    let version = store.run(|state| state.state_version).await.unwrap();
    assert_eq!(version, StateVersion(3));
}

#[tokio::test(start_paused = true)]
async fn scheduler_stops_the_move_at_a_checkpoint_without_any_request() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), 6.0));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 10)
        .await
        .unwrap();
    spawn(store.clone(), clock.clone());
    let request = ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some("north_forest".into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    };
    usecase::act(&store, clock, request).await.unwrap();
    time.advance_seconds(100);
    // 첫 판정(게임 10분 = 실제 100초)을 지나가게 한다.
    sleep(Duration::from_secs(101)).await;
    let position = store
        .run(|state| state.character.position.clone())
        .await
        .unwrap();
    assert!(matches!(
        position,
        Position::StoppedOnRoute {
            traveled_seconds: 600,
            ..
        }
    ));
}

fn move_request() -> ActionRequest {
    ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some("north_forest".into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    }
}

async fn safe_world(scale: f64) -> (Arc<ManualTime>, Arc<ScaledClock>, WorldStore) {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), scale));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 0)
        .await
        .unwrap();
    (time, clock, store)
}

/// 이동이 끝나는 게임 초 (시작 시각 기준 경과).
async fn travel_seconds(store: &WorldStore) -> u64 {
    store
        .run(|state| {
            state
                .travel
                .as_ref()
                .unwrap()
                .arrives_at()
                .seconds_since(GameTime(63_189_600))
        })
        .await
        .unwrap()
}

async fn arrived(store: &WorldStore) -> bool {
    store
        .run(|state| matches!(state.character.position, Position::AtNode { .. }))
        .await
        .unwrap()
}

#[test]
fn wait_at_scale_60_is_a_sixtieth() {
    let now = ClockReading {
        game_time: GameTime(0),
        time_scale: 60.0,
        server_time_ms: 0,
    };
    assert_eq!(real_wait(GameTime(1500), now), Duration::from_secs(25));
}

#[tokio::test(start_paused = true)]
async fn scale_60_arrives_after_a_sixtieth_of_the_game_time() {
    let (time, clock, store) = safe_world(60.0).await;
    spawn(store.clone(), clock.clone());
    usecase::act(&store, clock, move_request()).await.unwrap();
    let real = travel_seconds(&store).await / 60;
    time.advance_seconds(real + 1);
    sleep(Duration::from_secs(real + 2)).await;
    assert!(arrived(&store).await);
}

#[tokio::test(start_paused = true)]
async fn paused_clock_holds_the_jobs_until_it_resumes() {
    let (time, clock, store) = safe_world(6.0).await;
    spawn(store.clone(), clock.clone());
    usecase::act(&store, clock.clone(), move_request())
        .await
        .unwrap();
    // 전투가 시작돼 시계가 멈춘다: 실제 시간이 아무리 지나도 게임 시각이 같아 도착하지 않는다.
    clock.pause();
    time.advance_seconds(100_000);
    sleep(Duration::from_secs(100_000)).await;
    assert!(!arrived(&store).await);
    clock.resume();
    let real = travel_seconds(&store).await / 6;
    time.advance_seconds(real + 1);
    sleep(Duration::from_secs(real + 2)).await;
    assert!(arrived(&store).await);
}
