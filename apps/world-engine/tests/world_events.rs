//! 세계 사건 HTTP 통합 테스트: 플레이어 없이 사건이 열리고(스냅샷 `world`, 이벤트 조회), 개입(`contribute_event`)이 반영된다.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use serde_json::{Value, json};
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::{ManualTime, ScaledClock};
use world_engine::world::{DEV_WORLD_ID, WorldState, WorldStore, builtin_state};

const START: u64 = 63_189_600;
/// 게임 6 시간 = 실제 3600 초 (6배속): 세력 틱 한 번.
const ONE_TICK_REAL_SECONDS: u64 = 3_600;

struct World {
    app: Router,
    time: Arc<ManualTime>,
}

fn world(tweak: impl FnOnce(&mut WorldState)) -> World {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    let mut state = builtin_state().unwrap();
    tweak(&mut state);
    let worlds = HashMap::from([(DEV_WORLD_ID.to_string(), WorldStore::spawn(state))]);
    World {
        app: world_engine::router(AppState::new(worlds, clock)),
        time,
    }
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

async fn act(app: &Router, body: Value) -> (StatusCode, Value) {
    let request = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn contribute(id: &str, kind: &str, amount: u32, version: u64, key: &str) -> Value {
    json!({"action_id": "contribute_event", "target_id": id, "kind": kind, "amount": amount,
           "expected_state_version": version, "idempotency_key": key})
}

fn at_gorge(state: &mut WorldState) {
    state.character.position = Position::AtNode {
        location: LocationId::new("gray_gorge"),
    };
    state.character.food = 100;
}

async fn snapshot(app: &Router) -> Value {
    get(app, "/worlds/dev/snapshot").await.1
}

fn orc_event(snapshot: &Value) -> Value {
    snapshot["world"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["template"] == "orc_food_shortage")
        .unwrap()
        .clone()
}

#[tokio::test]
async fn the_world_opens_events_without_any_player_action() {
    let w = world(|_| {});
    let before = snapshot(&w.app).await;
    assert_eq!(before["world"]["factions"].as_array().unwrap().len(), 3);
    assert_eq!(before["world"]["events"], json!([]));

    w.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    let after = snapshot(&w.app).await;
    assert!(after["state_version"].as_u64() > before["state_version"].as_u64());
    let event = orc_event(&after);
    assert_eq!(event["state"], "active");
    assert_eq!(event["title"], "오크 식량난");
    assert_eq!(event["my_contribution"], Value::Null);

    let (_, page) = get(&w.app, "/worlds/dev/events?limit=10").await;
    let kinds: Vec<_> = page["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        kinds.contains(&"world_event_started".to_owned()),
        "{kinds:?}"
    );
    let line = page["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| {
            e["kind"] == "world_event_started"
                && e["payload"]["event"]["template"] == "orc_food_shortage"
        })
        .unwrap()["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(line.ends_with("식량난이 닥쳤다."), "{line}");
}

#[tokio::test]
async fn supplying_shows_my_contribution_and_a_replay_does_not_double_it() {
    let w = world(at_gorge);
    w.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    let snap = snapshot(&w.app).await;
    let id = orc_event(&snap)["id"].as_str().unwrap().to_owned();
    let version = snap["state_version"].as_u64().unwrap();
    assert!(
        snap["available_actions"]
            .as_array()
            .unwrap()
            .contains(&json!("contribute_event"))
    );

    let request = contribute(&id, "supply", 30, version, "supply-1");
    let (status, first) = act(&w.app, request.clone()).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, replay) = act(&w.app, request).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first, replay);

    let after = snapshot(&w.app).await;
    assert_eq!(orc_event(&after)["my_contribution"], json!({"amount": 30}));
    assert_eq!(after["character"]["food"], 70);
}

#[tokio::test]
async fn contribution_errors_use_the_contract_codes() {
    let w = world(at_gorge);
    w.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    let snap = snapshot(&w.app).await;
    let version = snap["state_version"].as_u64().unwrap();
    let (status, body) = act(&w.app, contribute("evt_999", "supply", 10, version, "k1")).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::NOT_FOUND, &json!("TARGET_NOT_FOUND"))
    );

    // 사건이 끝난 뒤에는 EVENT_NOT_ACTIVE (422, 거절 응답 모양 `{status, code, message, state_version}`).
    let id = orc_event(&snap)["id"].as_str().unwrap().to_owned();
    w.time.advance_seconds(ONE_TICK_REAL_SECONDS * 6);
    let snap = snapshot(&w.app).await;
    let version = snap["state_version"].as_u64().unwrap();
    let state = snap["world"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == json!(id))
        .map(|e| e["state"].clone());
    assert_eq!(state, Some(json!("expired")), "{snap}");
    let (status, body) = act(&w.app, contribute(&id, "supply", 10, version, "k2")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["status"], "rejected");
    assert_eq!(body["code"], "EVENT_NOT_ACTIVE");
    assert_eq!(body["state_version"], version);
}
