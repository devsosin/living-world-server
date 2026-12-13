//! `GET /worlds/{id}/events`: 빈 로그, 최신순, limit·before_seq 경계, 읽기 전용.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::time::GameTime;
use serde_json::{Value, json};
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::FrozenClock;

const START: u64 = 63_189_600;

fn app() -> Router {
    let clock = Arc::new(FrozenClock::new(GameTime(START)));
    world_engine::router(AppState::dev(clock).unwrap())
}

async fn get(app: &Router, path: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn act(app: &Router, body: Value) {
    let request = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
}

async fn version(app: &Router) -> u64 {
    get(app, "/worlds/dev/snapshot").await.1["state_version"]
        .as_u64()
        .unwrap()
}

/// 이동을 시작했다가 멈추기를 `rounds` 번 되풀이해 이벤트 `2 × rounds` 개를 만든다.
async fn make_events(app: &Router, rounds: u64) {
    for round in 0..rounds {
        let body = json!({"action_id": "move_to_location", "target_id": "north_forest",
            "expected_state_version": version(app).await, "idempotency_key": format!("m{round}")});
        act(app, body).await;
        let body = json!({"action_id": "cancel_move",
            "expected_state_version": version(app).await, "idempotency_key": format!("c{round}")});
        act(app, body).await;
    }
}

/// 실제 시각(`server_time_ms`)만 빼고 비교할 스냅샷.
async fn stable_snapshot(app: &Router) -> Value {
    let mut snapshot = get(app, "/worlds/dev/snapshot").await.1;
    snapshot["clock"]["server_time_ms"] = Value::Null;
    snapshot
}

fn seqs(body: &Value) -> Vec<u64> {
    body["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["seq"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn empty_log_gives_an_empty_page() {
    let app = app();
    let (status, body) = get(&app, "/worlds/dev/events").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["events"], json!([]));
    assert_eq!(body["next_before_seq"], Value::Null);
    assert_eq!(body["state_version"], 1);
}

#[tokio::test]
async fn events_come_newest_first_with_a_cursor() {
    let app = app();
    make_events(&app, 3).await; // seq 1..=6
    let (_, body) = get(&app, "/worlds/dev/events?limit=4").await;
    assert_eq!(seqs(&body), [6, 5, 4, 3]);
    assert_eq!(body["next_before_seq"], 3);
    let (_, rest) = get(&app, "/worlds/dev/events?limit=4&before_seq=3").await;
    assert_eq!(seqs(&rest), [2, 1]);
    assert_eq!(rest["next_before_seq"], Value::Null);
}

#[tokio::test]
async fn exact_fit_has_no_next_cursor_and_default_limit_applies() {
    let app = app();
    make_events(&app, 3).await;
    let (_, body) = get(&app, "/worlds/dev/events?limit=6").await;
    assert_eq!(seqs(&body).len(), 6);
    assert_eq!(body["next_before_seq"], Value::Null);
    let (_, defaulted) = get(&app, "/worlds/dev/events").await;
    assert_eq!(seqs(&defaulted).len(), 6);
}

#[tokio::test]
async fn limit_is_clamped_and_before_seq_outside_the_range_is_harmless() {
    let app = app();
    make_events(&app, 2).await;
    let (status, zero) = get(&app, "/worlds/dev/events?limit=0").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(seqs(&zero), [4]);
    let (_, huge) = get(&app, "/worlds/dev/events?limit=100000").await;
    assert_eq!(seqs(&huge), [4, 3, 2, 1]);
    let (_, none) = get(&app, "/worlds/dev/events?before_seq=1").await;
    assert_eq!(seqs(&none), Vec::<u64>::new());
    let (_, future) = get(&app, "/worlds/dev/events?before_seq=999").await;
    assert_eq!(seqs(&future), [4, 3, 2, 1]);
}

#[tokio::test]
async fn a_bad_query_is_a_client_error_and_unknown_world_is_not_found() {
    let app = app();
    let (status, _) = get(&app, "/worlds/dev/events?limit=abc").await;
    assert!(status.is_client_error(), "{status}");
    let (status, _) = get(&app, "/worlds/nowhere/events").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn reading_events_changes_nothing() {
    let app = app();
    make_events(&app, 1).await;
    let before = stable_snapshot(&app).await;
    for _ in 0..3 {
        get(&app, "/worlds/dev/events?limit=1").await;
    }
    let after = stable_snapshot(&app).await;
    assert_eq!(before, after);
    let (_, page) = get(&app, "/worlds/dev/events").await;
    assert_eq!(page["state_version"], after["state_version"]);
}
