//! 영속 통합 시험: 저장소가 있는 월드를 띄워 상태를 바꾸고, 같은 저장소로 다시 띄우면 같은 월드가 돌아온다.
//! 메모리 저장소 시험은 기본 실행, PostgreSQL 시험은 `#[ignore]` (`scripts/verify-db.sh`).
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::ids::AccountId;
use living_world_domain::world::static_world;
use living_world_storage::{
    AccountStore, CatalogStore, CharacterEvent, CharacterRegistry, MemoryStorage, OpsStore,
    PgStorage, WorldStorage,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::auth::ClientIpSource;
use world_engine::clock::ManualTime;
use world_engine::load_catalog_world;

const SCALE: f64 = 6.0;
const SEED: u64 = 7;

struct Running {
    app: AppState,
    router: Router,
    time: Arc<ManualTime>,
}

async fn start(storage: &Arc<dyn WorldStorage>) -> Running {
    start_after(storage, 0).await
}

/// 꺼져 있던 실제 시간 `offline_seconds` 뒤에 다시 띄운다 (손시계를 그만큼 앞서 시작한다).
async fn start_after(storage: &Arc<dyn WorldStorage>, offline_seconds: u64) -> Running {
    let time = Arc::new(ManualTime::new());
    time.advance_seconds(offline_seconds);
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

/// 이동 중에 꺼진 월드의 저장소를 만든다 (이동 10 km = 게임 2.5 시간 = 실제 1500 초, 6배속).
async fn stopped_mid_move(storage: &Arc<dyn WorldStorage>) -> Value {
    let first = start(storage).await;
    change_world(&first).await;
    let snapshot = get(&first.router, "/worlds/dev/snapshot").await;
    first.app.close_persistence().await;
    snapshot
}

fn game_time(snapshot: &Value) -> u64 {
    snapshot["clock"]["game_time_seconds"].as_u64().unwrap()
}

async fn short_stop_catches_up_before_serving(storage: Arc<dyn WorldStorage>) {
    let before = stopped_mid_move(&storage).await;
    // 꺼진 지 실제 3000 초(게임 5 시간): 도착 시각이 지났다. 첫 요청 전에 이미 따라잡혀 있다.
    let second = start_after(&storage, 3_000).await;
    let after = get(&second.router, "/worlds/dev/snapshot").await;
    assert_eq!(game_time(&after), game_time(&before) + 18_000);
    assert_ne!(after["character"]["position"]["type"], "on_route");
    assert!(after["seq"].as_u64() > before["seq"].as_u64());
    assert!(after["movement"].is_null());
    // 따라잡은 결과도 저장된다: 한 번 더 재시작해도 같은 월드다.
    second.app.close_persistence().await;
    let third = start_after(&storage, 0).await;
    let again = get(&third.router, "/worlds/dev/snapshot").await;
    assert_eq!(again["state_version"], after["state_version"]);
    assert_eq!(again["seq"], after["seq"]);
}

#[tokio::test]
async fn short_stop_catches_up_before_serving_in_memory() {
    short_stop_catches_up_before_serving(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_short_stop_catches_up_before_serving(pool: PgPool) {
    short_stop_catches_up_before_serving(Arc::new(PgStorage::from_pool(pool))).await;
}

#[tokio::test]
async fn a_stop_before_anything_is_due_only_moves_the_clock() {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let before = stopped_mid_move(&storage).await;
    // 실제 10 초 = 게임 1 분: 첫 조우 판정(10 분) 전이다.
    let second = start_after(&storage, 10).await;
    let after = get(&second.router, "/worlds/dev/snapshot").await;
    assert_eq!(game_time(&after), game_time(&before) + 60);
    assert_eq!(after["seq"], before["seq"]);
    assert_eq!(after["movement"]["to"], "north_forest");
}

#[tokio::test]
async fn a_stop_longer_than_seven_game_days_is_capped() {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let before = stopped_mid_move(&storage).await;
    // 실제 100 만 초(게임 6 백만 초 ≫ 7 일): 시계는 7 일(604800 초)만 앞선다.
    let second = start_after(&storage, 1_000_000).await;
    let after = get(&second.router, "/worlds/dev/snapshot").await;
    assert_eq!(game_time(&after), game_time(&before) + 604_800);
    assert_ne!(after["character"]["position"]["type"], "on_route");
}

#[tokio::test]
async fn same_saved_world_and_same_elapsed_time_give_the_same_result() {
    let source: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    stopped_mid_move(&source).await;
    let saved = source.load("dev").await.unwrap().unwrap();
    let character = saved.characters[0].character_id;
    let events: Vec<CharacterEvent> = source
        .recent_events("dev", character, 100)
        .await
        .unwrap()
        .into_iter()
        .map(|event| CharacterEvent {
            character_id: character,
            event,
        })
        .collect();
    let copy: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    copy.commit("dev", &events, &saved).await.unwrap();
    let first = start_after(&source, 20_000).await;
    let second = start_after(&copy, 20_000).await;
    assert_eq!(
        get(&first.router, "/worlds/dev/snapshot").await,
        get(&second.router, "/worlds/dev/snapshot").await
    );
    assert_eq!(
        get(&first.router, "/worlds/dev/events").await,
        get(&second.router, "/worlds/dev/events").await
    );
}

/// DB(여기서는 메모리 카탈로그)에서 읽은 카탈로그로 띄운 월드를 JSON 시드로 띄운 월드와 같게 보고, 재시작해도 같은 월드가 돌아온다.
async fn catalog_world_equals_seed_world_and_survives_restart<S>(storage: Arc<S>)
where
    S: WorldStorage + CatalogStore + 'static,
{
    let from_db = load_catalog_world(&*storage, None).await.unwrap();
    // 변경 번호만 DB 에서 온다 (시드만 쓰는 월드는 0).
    assert_eq!(from_db.catalog_version, 1);
    let mut seed_world = static_world().unwrap();
    seed_world.catalog_version = from_db.catalog_version;
    assert_eq!(from_db, seed_world);
    let report = storage.load_catalog().await.unwrap();
    assert_eq!(report.catalog_version, 1);

    let world_storage: Arc<dyn WorldStorage> = storage.clone();
    let start = |catalog| {
        let world_storage = Arc::clone(&world_storage);
        async move {
            let time = Arc::new(ManualTime::new());
            let app = world_engine::persisted_with(
                catalog,
                world_storage,
                time.clone(),
                SCALE,
                Some(SEED),
            )
            .await
            .unwrap();
            Running {
                router: world_engine::router(app.clone()),
                app,
                time,
            }
        }
    };
    let first = start(from_db).await;
    let seed_world = start_fresh_seed_snapshot().await;
    let before = get(&first.router, "/worlds/dev/snapshot").await;
    assert_eq!(
        before, seed_world,
        "DB 카탈로그와 JSON 시드의 새 월드 스냅샷이 같다"
    );
    change_world(&first).await;
    let changed = get(&first.router, "/worlds/dev/snapshot").await;
    first.app.close_persistence().await;

    // 재시작: 시드를 다시 적용해도 번호가 그대로(멱등)이고 같은 월드가 돌아온다.
    let again = load_catalog_world(&*storage, None).await.unwrap();
    assert_eq!(storage.load_catalog().await.unwrap().catalog_version, 1);
    let second = start(again).await;
    assert_eq!(get(&second.router, "/worlds/dev/snapshot").await, changed);
}

async fn start_fresh_seed_snapshot() -> Value {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let world = start(&storage).await;
    get(&world.router, "/worlds/dev/snapshot").await
}

#[tokio::test]
async fn memory_catalog_world_equals_seed_world_and_survives_restart() {
    catalog_world_equals_seed_world_and_survives_restart(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_catalog_world_equals_seed_world_and_survives_restart(pool: PgPool) {
    catalog_world_equals_seed_world_and_survives_restart(Arc::new(PgStorage::from_pool(pool)))
        .await;
}

/// 놓기 → 저장 → 재시작: 진형이 같은 칸으로 돌아오고 옛 저장본(진형 필드 없음)도 그대로 열린다.
async fn formation_survives_a_restart(storage: Arc<dyn WorldStorage>) {
    let first = start(&storage).await;
    let me = get(&first.router, "/worlds/dev/snapshot").await["character"]["id"].clone();
    act(
        &first.router,
        json!({"action_id": "set_formation",
               "formation": {"cells": [{"unit_id": me, "col": 4, "row": 6}]},
               "expected_state_version": 1, "idempotency_key": "f1"}),
    )
    .await;
    let before = get(&first.router, "/worlds/dev/snapshot").await;
    first.app.close_persistence().await;

    let second = start(&storage).await;
    let after = get(&second.router, "/worlds/dev/snapshot").await;
    assert_eq!(after["formation"], before["formation"]);
    assert_eq!(
        after["formation"]["cells"],
        json!([{"unit_id": me, "col": 4, "row": 6}])
    );
    // 해제도 저장된다.
    act(
        &second.router,
        json!({"action_id": "set_formation", "formation": {"cells": []},
               "expected_state_version": 2, "idempotency_key": "f2"}),
    )
    .await;
    second.app.close_persistence().await;
    let third = start(&storage).await;
    assert_eq!(
        get(&third.router, "/worlds/dev/snapshot").await["formation"]["cells"],
        json!([])
    );
}

#[tokio::test]
async fn memory_storage_keeps_the_formation_across_a_restart() {
    formation_survives_a_restart(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_keeps_the_formation_across_a_restart(pool: PgPool) {
    formation_survives_a_restart(Arc::new(PgStorage::from_pool(pool))).await;
}

/// 계정·캐릭터 장부까지 같은 저장소로 이은 앱 (시작 조립 `build` 가 하는 연결).
async fn start_with_accounts<S>(storage: &Arc<S>) -> Running
where
    S: WorldStorage + AccountStore + CharacterRegistry + 'static,
{
    let world: Arc<dyn WorldStorage> = storage.clone();
    let time = Arc::new(ManualTime::new());
    let app = world_engine::persisted(world, time.clone(), SCALE, Some(SEED))
        .await
        .unwrap()
        .with_characters(storage.clone())
        .with_accounts(storage.clone(), ClientIpSource::Peer);
    app.sync_owners().await.unwrap();
    Running {
        router: world_engine::router(app.clone()),
        app,
        time,
    }
}

async fn post_json(
    router: &Router,
    path: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::post(path).header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    call(router, request.body(Body::from(body.to_string())).unwrap()).await
}

async fn get_as(router: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    let request = Request::get(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    call(router, request).await
}

/// 가입한 캐릭터와 계정은 재시작 뒤에도 같은 세션으로 돌아온다 (소유가 새 행과 함께 저장된다).
async fn a_signed_up_character_and_session_survive_a_restart<S>(storage: Arc<S>)
where
    S: WorldStorage + AccountStore + CharacterRegistry + 'static,
{
    let first = start_with_accounts(&storage).await;
    let (_, guest) = post_json(&first.router, "/auth/guest", None, json!(null)).await;
    let token = guest["session_token"].as_str().unwrap().to_owned();
    let (status, created) = post_json(
        &first.router,
        "/characters",
        Some(&token),
        json!({"name": "신입"}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["character"]["character_id"].as_u64().unwrap();
    // 저장은 비동기 대기열이다: 닫으면 모두 쓴다.
    first.app.close_persistence().await;

    let second = start_with_accounts(&storage).await;
    let (status, me) = get_as(&second.router, "/me", &token).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["account_id"], guest["account_id"]);
    assert_eq!(me["characters"][0]["character_id"], id);
    assert_eq!(me["characters"][0]["name"], "신입");
    assert_eq!(me["can_create_character"], false);
    let account = AccountId::new(guest["account_id"].as_str().unwrap());
    assert_eq!(storage.owned_by("dev", &account).await.unwrap(), vec![id]);
}

#[tokio::test]
async fn memory_storage_signed_up_character_and_session_survive_a_restart() {
    a_signed_up_character_and_session_survive_a_restart(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_signed_up_character_and_session_survive_a_restart(pool: PgPool) {
    a_signed_up_character_and_session_survive_a_restart(Arc::new(PgStorage::from_pool(pool))).await;
}

/// 운영자 일시정지(SRV-78)는 재시작을 넘어 이어진다: 꺼져 있던 시간을 따라잡지 않고, 시계는 멈춘 채 시작하며, 새 행동은 거절한다.
/// 재개하면 멈춘 자리에서 이어진다.
async fn pause_survives_a_restart_without_catch_up<S>(storage: Arc<S>)
where
    S: WorldStorage + OpsStore + 'static,
{
    let world_storage: Arc<dyn WorldStorage> = storage.clone();
    let ops: Arc<dyn OpsStore> = storage;
    let time = Arc::new(ManualTime::new());
    let mut first = world_engine::persisted(world_storage.clone(), time.clone(), SCALE, Some(SEED))
        .await
        .unwrap()
        .with_ops_store(ops.clone());
    first.set_admin_token(Some("admin".to_owned()));
    let router = world_engine::router(first.clone());
    let running = Running {
        app: first.clone(),
        router: router.clone(),
        time: time.clone(),
    };
    change_world(&running).await;
    let pause = Request::post("/admin/world/pause")
        .header(header::AUTHORIZATION, "Bearer admin")
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(&router, pause).await.0, StatusCode::OK);
    let before = get(&router, "/worlds/dev/snapshot").await;
    first.close_persistence().await;
    assert!(ops.pause_state("dev").await.unwrap().unwrap().paused);

    // 실제 3000 초(게임 5 시간: 이동이 끝나고도 남는 시간) 뒤에 다시 띄운다.
    let time = Arc::new(ManualTime::new());
    time.advance_seconds(3_000);
    let paused = ops
        .pause_state("dev")
        .await
        .unwrap()
        .is_some_and(|s| s.paused);
    let mut second = world_engine::persisted_using(
        static_world().unwrap(),
        world_storage,
        time.clone(),
        SCALE,
        Some(SEED),
        world_engine::Scheduler::InProcess,
        paused,
    )
    .await
    .unwrap()
    .with_ops_store(ops);
    second.set_admin_token(Some("admin".to_owned()));
    let router = world_engine::router(second.clone());
    let after = get(&router, "/worlds/dev/snapshot").await;
    assert_eq!(
        game_time(&after),
        game_time(&before),
        "멈춘 시간은 따라잡지 않는다"
    );
    assert_eq!(
        after["movement"]["to"], "north_forest",
        "이동이 그대로 남아 있다"
    );
    assert_eq!(after["state_version"], before["state_version"]);
    time.advance_seconds(3_000);
    assert_eq!(
        game_time(&get(&router, "/worlds/dev/snapshot").await),
        game_time(&before)
    );
    let blocked = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"action_id": "set_tactic", "target_id": "defend",
                   "expected_state_version": after["state_version"], "idempotency_key": "p1"})
            .to_string(),
        ))
        .unwrap();
    let (status, body) = call(&router, blocked).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "WORLD_PAUSED");

    // 재개하면 거기서부터 흐른다.
    let resume = Request::post("/admin/world/resume")
        .header(header::AUTHORIZATION, "Bearer admin")
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(&router, resume).await.0, StatusCode::OK);
    time.advance_seconds(100);
    assert_eq!(
        game_time(&get(&router, "/worlds/dev/snapshot").await),
        game_time(&before) + 600
    );
}

#[tokio::test]
async fn memory_storage_keeps_the_pause_across_a_restart() {
    pause_survives_a_restart_without_catch_up(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_keeps_the_pause_across_a_restart(pool: PgPool) {
    pause_survives_a_restart_without_catch_up(Arc::new(PgStorage::from_pool(pool))).await;
}
