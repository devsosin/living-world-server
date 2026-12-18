//! HTTP 통합 테스트: 실제 라우터를 프로세스 안에서 `oneshot` 으로 호출한다 (소켓 없음).
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::time::GameTime;
use serde_json::{Value, json};
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::{Clock, FrozenClock, ManualTime, ScaledClock};
use world_engine::world::{DEV_WORLD_ID, WorldStore, builtin_state};

const START: u64 = 63_189_600;

fn app() -> (Router, Arc<FrozenClock>) {
    let clock = Arc::new(FrozenClock::new(GameTime(START)));
    let state = AppState::dev(clock.clone()).unwrap();
    (world_engine::router(state), clock)
}

/// 첫 경로(gate - north_forest)의 위험도를 정한 개발 월드 (조우를 확정하거나 없앤다).
fn app_with_danger(clock: Arc<dyn Clock>, danger: u8) -> Router {
    let mut state = builtin_state().unwrap();
    state.map.routes[0].danger = danger;
    let worlds = HashMap::from([(DEV_WORLD_ID.to_string(), WorldStore::spawn(state))]);
    world_engine::router(AppState::new(worlds, clock))
}

async fn call(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get(app: &Router, path: &str) -> (StatusCode, Value) {
    call(app, Request::get(path).body(Body::empty()).unwrap()).await
}

async fn post_raw(app: &Router, path: &str, body: String) -> (StatusCode, Value) {
    let request = Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    call(app, request).await
}

async fn act(app: &Router, body: Value) -> (StatusCode, Value) {
    post_raw(app, "/worlds/dev/actions", body.to_string()).await
}

fn mv(target: &str, version: u64, key: &str) -> Value {
    json!({"action_id": "move_to_location", "target_id": target,
           "expected_state_version": version, "idempotency_key": key})
}

fn cancel(version: u64, key: &str) -> Value {
    json!({"action_id": "cancel_move", "expected_state_version": version, "idempotency_key": key})
}

async fn snapshot(app: &Router) -> Value {
    get(app, "/worlds/dev/snapshot").await.1
}

#[tokio::test]
async fn health_is_ok() {
    let (app, _) = app();
    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn snapshot_shows_initial_state() {
    let (app, _) = app();
    let (status, body) = get(&app, "/worlds/dev/snapshot").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state_version"], 1);
    assert_eq!(body["seq"], 0);
    assert_eq!(body["character"]["position"]["location"], "gate");
    assert_eq!(body["movement"], Value::Null);
    assert_eq!(body["clock"]["game_time_seconds"], START);
    assert_eq!(
        body["available_actions"],
        json!([
            "move_to_location",
            "move_to_point",
            "approach_nearby",
            "rest",
            "use_item",
            "discard_item",
            "buy_item",
            "sell_item",
            "recruit_mercenary",
            "train_dummy",
            "start_training",
            "party_create",
            "choose_starting_weapon",
            "talk_npc",
            "set_tactic",
            "set_formation"
        ])
    );
}

#[tokio::test]
async fn move_is_accepted_and_goes_on_route() {
    let (app, _) = app();
    let (status, body) = act(&app, mv("north_forest", 1, "k1")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "accepted");
    assert_eq!(body["state_version"], 2);
    assert_eq!(body["game_start_seconds"], START);
    // 성문-숲 10 km: 도로 4 km/h → 게임 2.5 시간 = 실제 25 분 (6배속).
    assert_eq!(body["game_end_seconds"], START + 9000);
    assert_eq!(body["real_duration_seconds"], 1500);
    assert_eq!(
        body["available_actions"],
        json!([
            "cancel_move",
            "set_move_mode",
            "use_item",
            "discard_item",
            "party_create",
            "choose_starting_weapon",
            "set_tactic",
            "set_formation"
        ])
    );
    let snap = snapshot(&app).await;
    assert_eq!(snap["state_version"], 2);
    assert_eq!(snap["seq"], 1);
    assert_eq!(snap["movement"]["to"], "north_forest");
    assert_eq!(snap["character"]["position"]["type"], "on_route");
    assert_eq!(
        snap["available_actions"],
        json!([
            "cancel_move",
            "set_move_mode",
            "use_item",
            "discard_item",
            "party_create",
            "choose_starting_weapon",
            "set_tactic",
            "set_formation"
        ])
    );
}

#[tokio::test]
async fn stale_version_is_409_and_changes_nothing() {
    let (app, _) = app();
    let (status, body) = act(&app, mv("north_forest", 7, "k1")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["status"], "rejected");
    assert_eq!(body["code"], "STALE_STATE_VERSION");
    assert_eq!(body["state_version"], 1);
    assert_eq!(snapshot(&app).await["state_version"], 1);
}

#[tokio::test]
async fn same_key_same_request_applies_once() {
    let (app, _) = app();
    let first = act(&app, mv("north_forest", 1, "k1")).await;
    let second = act(&app, mv("north_forest", 1, "k1")).await;
    assert_eq!(first, second);
    let snap = snapshot(&app).await;
    assert_eq!(snap["state_version"], 2);
    assert_eq!(snap["seq"], 1);
}

#[tokio::test]
async fn same_key_different_request_is_422() {
    let (app, _) = app();
    act(&app, mv("north_forest", 1, "k1")).await;
    let (status, body) = act(&app, mv("east_trade_road", 1, "k1")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "IDEMPOTENCY_KEY_CONFLICT");
}

#[tokio::test]
async fn rule_violations_map_to_codes_without_changing_state() {
    let (app, _) = app();
    let cases = [
        (mv("gray_gorge", 1, "a"), 422, "NOT_ADJACENT"),
        (mv("nowhere", 1, "b"), 404, "TARGET_NOT_FOUND"),
        (mv("gate", 1, "c"), 422, "INVALID_ACTION"),
        (cancel(1, "d"), 422, "NOT_MOVING"),
        (
            json!({"action_id": "move_to_location", "expected_state_version": 1, "idempotency_key": "f"}),
            422,
            "INVALID_ACTION",
        ),
    ];
    for (request, http, code) in cases {
        let (status, body) = act(&app, request).await;
        assert_eq!(status.as_u16(), http, "{code}");
        assert_eq!(body["code"], code);
        assert_eq!(body["state_version"], 1);
    }
    let snap = snapshot(&app).await;
    assert_eq!(
        (snap["state_version"].clone(), snap["seq"].clone()),
        (json!(1), json!(0))
    );
}

#[tokio::test]
async fn second_move_while_moving_redirects() {
    let (app, _) = app();
    act(&app, mv("north_forest", 1, "k1")).await;
    let (status, body) = act(&app, mv("east_trade_road", 2, "k2")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn malformed_body_and_unknown_world_are_rejected_shapes() {
    let (app, _) = app();
    let (status, body) = post_raw(
        &app,
        "/worlds/dev/actions",
        "{\"action_id\":\"fly\"}".into(),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        (body["status"].clone(), body["code"].clone()),
        (json!("rejected"), json!("INVALID_ACTION"))
    );
    let (status, body) = get(&app, "/worlds/other/snapshot").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "TARGET_NOT_FOUND");
    let (status, _) = act_other(&app).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn act_other(app: &Router) -> (StatusCode, Value) {
    post_raw(
        app,
        "/worlds/other/actions",
        mv("north_forest", 1, "k").to_string(),
    )
    .await
}

#[tokio::test]
async fn cancel_stops_on_route_and_allows_either_end() {
    let clock = Arc::new(FrozenClock::new(GameTime(START)));
    let app = app_with_danger(clock.clone(), 0);
    act(&app, mv("north_forest", 1, "k1")).await;
    clock.set(GameTime(START + 600));
    let (status, body) = act(&app, cancel(2, "k2")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["game_start_seconds"], Value::Null);
    assert_eq!(body["real_duration_seconds"], 0);
    let snap = snapshot(&app).await;
    assert_eq!(snap["character"]["position"]["type"], "stopped_on_route");
    assert_eq!(snap["character"]["position"]["traveled_seconds"], 600);
    assert_eq!(snap["movement"], Value::Null);
    assert_eq!(snap["state_version"], 3);
    let back = act(&app, mv("gate", 3, "k3")).await;
    assert_eq!(back.1["status"], "accepted");
    assert_eq!(back.1["game_end_seconds"], START + 600 + 600);
}

#[tokio::test]
async fn request_cannot_inject_state() {
    let (app, _) = app();
    let mut body = mv("north_forest", 1, "k1");
    body["character"] = json!({"hp": 1});
    body["state_version"] = json!(99);
    body["position"] = json!({"type": "at_node", "location": "gray_gorge"});
    act(&app, body).await;
    let snap = snapshot(&app).await;
    assert_eq!(snap["state_version"], 2);
    assert_eq!(snap["character"]["hp"], 82);
    assert_eq!(snap["character"]["position"]["to"], "north_forest");
}

#[tokio::test]
async fn snapshot_progress_follows_the_clock_and_arrival_confirms_position() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    let app = app_with_danger(clock, 0);
    act(&app, mv("north_forest", 1, "k1")).await;

    time.advance_seconds(100);
    let snap = snapshot(&app).await;
    assert_eq!(snap["clock"]["game_time_seconds"], START + 600);
    assert_eq!(snap["clock"]["time_scale"], 6.0);
    let first = snap["movement"]["progress"].as_f64().unwrap();
    assert!((first - 600.0 / 9000.0).abs() < 1e-9);

    time.advance_seconds(100);
    let later = snapshot(&app).await["movement"]["progress"]
        .as_f64()
        .unwrap();
    assert!(later > first);

    time.advance_seconds(1400);
    let done = snapshot(&app).await;
    assert_eq!(done["movement"], Value::Null);
    assert_eq!(done["character"]["position"]["location"], "north_forest");
    assert_eq!(done["state_version"], 3);
    assert!(done["seq"].as_u64().unwrap() >= 2);
}

#[tokio::test]
async fn client_sent_time_cannot_move_the_clock() {
    let (app, _) = app();
    let mut body = mv("north_forest", 1, "k1");
    body["clock"] = json!({"game_time_seconds": 1});
    body["game_time_seconds"] = json!(1);
    act(&app, body).await;
    assert_eq!(snapshot(&app).await["clock"]["game_time_seconds"], START);
}

#[tokio::test]
async fn dangerous_route_stops_the_move_on_route_with_an_encounter() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 600.0));
    let app = app_with_danger(clock, 10);
    act(&app, mv("north_forest", 1, "k1")).await;
    time.advance_seconds(1);
    let snap = snapshot(&app).await;
    assert_eq!(snap["character"]["position"]["type"], "stopped_on_route");
    assert_eq!(snap["character"]["position"]["traveled_seconds"], 600);
    assert_eq!(snap["movement"], Value::Null);
    assert!(snap["encounter"].is_object());
    assert_eq!(snap["state_version"], 3);
}

/// 도감 발견 기록을 미리 채운 개발 월드.
fn app_with_codex(discover: &[(&str, &str)]) -> Router {
    let mut state = builtin_state().unwrap();
    for (table, id) in discover {
        state.codex.record(table, id);
    }
    let worlds = HashMap::from([(DEV_WORLD_ID.to_string(), WorldStore::spawn(state))]);
    let clock = Arc::new(FrozenClock::new(GameTime(START)));
    world_engine::router(AppState::new(worlds, clock))
}

#[tokio::test]
async fn codex_lists_only_discovered_entries_and_hides_the_rest() {
    let app = app_with_codex(&[("species", "forest_boar"), ("species", "bog_lurker")]);
    let (status, body) = get(&app, "/api/codex/species").await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<&str> = body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["bog_lurker", "forest_boar"]);
    assert_eq!(body["entries"][1]["capturable"], true);
    // 능력치·보상 같은 밸런스 수치는 싣지 않는다.
    assert!(body["entries"][1].get("stats").is_none());

    let (_, index) = get(&app, "/api/codex").await;
    let species = index["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["table"] == "species")
        .unwrap();
    assert_eq!(species["count"], 2);
    assert_eq!(index["codex_rev"], body["codex_rev"]);
}

#[tokio::test]
async fn codex_since_etag_and_unknown_table() {
    let app = app_with_codex(&[("species", "forest_boar"), ("species", "bog_lurker")]);
    let (_, all) = get(&app, "/api/codex/species").await;
    let first = all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["discovered_rev"].as_u64().unwrap())
        .min()
        .unwrap();
    let (_, newer) = get(&app, &format!("/api/codex/species?since={first}")).await;
    assert_eq!(newer["entries"].as_array().unwrap().len(), 1);

    let response = app
        .clone()
        .oneshot(Request::get("/api/codex").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let etag = response.headers().get(header::ETAG).unwrap().clone();
    let again = Request::builder()
        .uri("/api/codex")
        .header(header::IF_NONE_MATCH, etag)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(again).await.unwrap().status(),
        StatusCode::NOT_MODIFIED
    );

    let (status, _) = get(&app, "/api/codex/shops").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn undiscovered_items_never_appear_in_the_codex() {
    let app = app_with_codex(&[]);
    let (_, items) = get(&app, "/api/codex/items").await;
    let all_ids: Vec<&str> = items["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert!(!all_ids.contains(&"bloodfang_dagger"));
    let (_, dungeons) = get(&app, "/api/codex/dungeons").await;
    assert!(dungeons["entries"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn set_formation_is_stored_and_shown_in_the_snapshot_and_bad_input_is_invalid_action() {
    let (app, _) = app();
    let snap = snapshot(&app).await;
    assert_eq!(snap["formation"]["grid"]["cols"], 12);
    assert_eq!(
        snap["formation"]["grid"]["allowed"]
            .as_array()
            .unwrap()
            .len(),
        24
    );
    assert_eq!(snap["formation"]["cells"], json!([]));
    let me = snap["character"]["id"].clone();
    let (status, body) = act(
        &app,
        json!({"action_id": "set_formation",
               "formation": {"cells": [{"unit_id": me, "col": 3, "row": 2}]},
               "expected_state_version": 1, "idempotency_key": "f1"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["game_start_seconds"].is_null() && body["game_end_seconds"].is_null());
    let snap = snapshot(&app).await;
    assert_eq!(
        snap["formation"]["cells"],
        json!([{"unit_id": me, "col": 3, "row": 2}])
    );
    let (status, body) = act(
        &app,
        json!({"action_id": "set_formation",
               "formation": {"cells": [{"unit_id": me, "col": 0, "row": 2}]},
               "expected_state_version": 2, "idempotency_key": "f2"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "INVALID_ACTION");
    assert_eq!(snapshot(&app).await["state_version"], 2);
}
