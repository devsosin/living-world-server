//! 영속 통합 시험: 저장소가 있는 월드를 띄워 상태를 바꾸고, 같은 저장소로 다시 띄우면 같은 월드가 돌아온다.
//! 메모리 저장소 시험은 기본 실행, PostgreSQL 시험은 `#[ignore]` (`scripts/verify-db.sh`).
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_storage::{MemoryStorage, PgStorage, WorldStorage};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::ManualTime;

const SCALE: f64 = 6.0;
const SEED: u64 = 7;

struct Running {
    app: AppState,
    router: Router,
    time: Arc<ManualTime>,
}

async fn start(storage: &Arc<dyn WorldStorage>) -> Running {
    let time = Arc::new(ManualTime::new());
    let app = world_engine::persisted(Arc::clone(storage), time.clone(), SCALE, Some(SEED))
        .await
        .unwrap();
    Running {
        router: world_engine::router(app.clone()),
        app,
        time,
    }
}

async fn call(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get(router: &Router, path: &str) -> Value {
    call(router, Request::get(path).body(Body::empty()).unwrap())
        .await
        .1
}

async fn act(router: &Router, body: Value) -> Value {
    let request = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let (status, body) = call(router, request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

/// 상태를 바꾸는 행동 둘: 전술 변경, 이동 시작 (이벤트 둘·예약 작업·진행 중 이동이 생긴다).
async fn change_world(world: &Running) {
    act(
        &world.router,
        json!({"action_id": "set_tactic", "target_id": "attack",
               "expected_state_version": 1, "idempotency_key": "k1"}),
    )
    .await;
    act(
        &world.router,
        json!({"action_id": "move_to_location", "target_id": "north_forest",
               "expected_state_version": 2, "idempotency_key": "k2"}),
    )
    .await;
}

async fn restart_restores_the_same_world(storage: Arc<dyn WorldStorage>) {
    let first = start(&storage).await;
    change_world(&first).await;
    let before = get(&first.router, "/worlds/dev/snapshot").await;
    let events_before = get(&first.router, "/worlds/dev/events").await;
    assert_eq!(before["state_version"], 3);
    assert_eq!(before["seq"], 2);
    first.app.close_persistence().await;

    let second = start(&storage).await;
    assert_eq!(get(&second.router, "/worlds/dev/snapshot").await, before);
    assert_eq!(
        get(&second.router, "/worlds/dev/events").await,
        events_before
    );

    // 복원한 예약 작업이 살아 있다: 시간이 지나면 이동이 끝나거나 조우로 멈춘다.
    second.time.advance_seconds(3_000);
    let later = get(&second.router, "/worlds/dev/snapshot").await;
    assert_ne!(later["character"]["position"]["type"], "on_route");
    assert!(later["state_version"].as_u64() > before["state_version"].as_u64());
    // 이벤트 순번은 이어진다 (복원 뒤 새 이벤트가 3부터).
    assert!(later["seq"].as_u64() > before["seq"].as_u64());
}

#[tokio::test]
async fn memory_storage_restart_restores_the_same_world() {
    restart_restores_the_same_world(Arc::new(MemoryStorage::new())).await;
}

#[tokio::test]
async fn fresh_storage_starts_a_new_world_and_saves_a_baseline() {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let world = start(&storage).await;
    let snapshot = get(&world.router, "/worlds/dev/snapshot").await;
    assert_eq!(snapshot["state_version"], 1);
    world.app.close_persistence().await;
    assert!(storage.load("dev").await.unwrap().is_some());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_restart_restores_the_same_world(pool: PgPool) {
    restart_restores_the_same_world(Arc::new(PgStorage::from_pool(pool))).await;
}
