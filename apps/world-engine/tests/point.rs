//! 지점 이동(`move_to_point`)과 경로 미리보기 HTTP 통합 테스트: 수동 시계로 시간을 흘린다.
//! 성문(30,70) - 북쪽 숲(30,60) 도로는 10 km, 게임 9000 초(실제 1500 초, 6배속)다.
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
use world_engine::clock::{ManualTime, ScaledClock};
use world_engine::world::{DEV_WORLD_ID, WorldState, WorldStore, builtin_state};

const START: u64 = 63_189_600;

struct World {
    app: Router,
    time: Arc<ManualTime>,
}

/// 실제 지도에서 `tweak` 만 바꿔 시작하는 월드 (배율 `scale`).
fn world(scale: f64, tweak: impl FnOnce(&mut WorldState)) -> World {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), scale));
    let mut state = builtin_state().unwrap();
    tweak(&mut state);
    let worlds = HashMap::from([(DEV_WORLD_ID.to_string(), WorldStore::spawn(state))]);
    World {
        app: world_engine::router(AppState::new(worlds, clock)),
        time,
    }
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

async fn act(app: &Router, body: Value) -> (StatusCode, Value) {
    let request = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    call(app, request).await
}

fn to_point(x: f64, y: f64, version: u64, key: &str) -> Value {
    json!({"action_id": "move_to_point", "target": {"x": x, "y": y},
           "expected_state_version": version, "idempotency_key": key})
}

fn cancel(version: u64, key: &str) -> Value {
    json!({"action_id": "cancel_move", "expected_state_version": version, "idempotency_key": key})
}

async fn snapshot(app: &Router) -> Value {
    get(app, "/worlds/dev/snapshot").await.1
}

#[tokio::test]
async fn preview_computes_the_path_and_changes_nothing() {
    let w = world(6.0, |_| {});
    let before = snapshot(&w.app).await;
    let (status, body) = get(&w.app, "/worlds/dev/path_preview?x=30&y=64").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["path"]["mode"], "walk");
    // 도로 6 km ÷ 4 km/h = 1.5 시간.
    assert_eq!(body["path"]["total_seconds"], 5400);
    assert_eq!(body["state_version"], 1);
    w.time.advance_seconds(10);
    get(&w.app, "/worlds/dev/path_preview?x=30&y=64&mode=walk").await;
    let after = snapshot(&w.app).await;
    assert_eq!(after["state_version"], before["state_version"]);
    assert_eq!(after["seq"], before["seq"]);
    assert_eq!(after["character"], before["character"]);
    assert_eq!(after["movement"], Value::Null);
    assert_eq!(after["clock"]["game_time_seconds"], START + 60);
}

#[tokio::test]
async fn preview_rejects_unreachable_out_of_range_and_unknown_modes() {
    let w = world(6.0, |_| {});
    // 강(물) 한가운데.
    let (status, body) = get(&w.app, "/worlds/dev/path_preview?x=48.5&y=80.5").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["status"], "rejected");
    assert_eq!(body["code"], "UNREACHABLE");
    let (status, body) = get(&w.app, "/worlds/dev/path_preview?x=150&y=5").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "INVALID_ACTION");
    let (status, body) = get(&w.app, "/worlds/dev/path_preview?x=30&y=64&mode=flying").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "INVALID_ACTION");
    assert_eq!(snapshot(&w.app).await["state_version"], 1);
}

#[tokio::test]
async fn road_is_faster_than_the_same_distance_off_road() {
    let w = world(6.0, |_| {});
    let road = get(&w.app, "/worlds/dev/path_preview?x=30&y=64").await.1;
    let off_road = get(&w.app, "/worlds/dev/path_preview?x=36&y=70").await.1;
    let km = |body: &Value| body["path"]["total_distance_km"].as_f64().unwrap();
    assert!((km(&road) - km(&off_road)).abs() < 0.1, "같은 6 km");
    assert!(
        off_road["path"]["total_seconds"].as_u64().unwrap()
            > road["path"]["total_seconds"].as_u64().unwrap() * 13 / 10
    );
}

#[tokio::test]
async fn off_road_move_progresses_and_arrives_at_the_point() {
    let w = world(6.0, |state| {
        for region in &mut state.map.regions {
            region.danger = 0;
        }
        state
            .map
            .routes
            .iter_mut()
            .for_each(|route| route.danger = 0);
    });
    let (status, accepted) = act(&w.app, to_point(36.0, 70.0, 1, "k1")).await;
    assert_eq!(status, StatusCode::OK);
    let total = accepted["game_end_seconds"].as_u64().unwrap() - START;
    assert_eq!(accepted["game_start_seconds"], START);
    assert!(
        total > 5400 * 13 / 10,
        "도로 밖 6 km 는 도로(1.5 시간)보다 느리다"
    );
    assert_eq!(accepted["real_duration_seconds"], total.div_ceil(6));
    assert_eq!(
        accepted["available_actions"],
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

    w.time.advance_seconds(100);
    let snap = snapshot(&w.app).await;
    let movement = &snap["movement"];
    assert!(movement.get("route").is_none());
    assert_eq!(movement["path"]["points"][0], json!({"x": 30.0, "y": 70.0}));
    assert_eq!(movement["path"]["total_seconds"], total);
    let progress = movement["progress"].as_f64().unwrap();
    assert!((progress - 600.0 / total as f64).abs() < 1e-9);
    assert_eq!(snap["character"]["position"]["type"], "on_path");
    let x = movement["point"]["x"].as_f64().unwrap();
    assert!(x > 30.0 && x < 36.0);

    w.time.advance_seconds(total.div_ceil(6));
    let done = snapshot(&w.app).await;
    assert_eq!(done["movement"], Value::Null);
    assert_eq!(
        done["character"]["position"],
        json!({"type": "at_point", "point": {"x": 36.0, "y": 70.0}})
    );
    assert_eq!(done["state_version"], 3);
    // 멈춘 지점에서 다시 출발할 수 있다 (지점 이동만, 후보에도 있다).
    assert_eq!(
        done["available_actions"],
        json!([
            "move_to_point",
            "approach_nearby",
            "use_item",
            "discard_item",
            "party_create",
            "choose_starting_weapon",
            "set_tactic",
            "set_formation"
        ]),
    );
    let (status, _) = act(&w.app, to_point(30.0, 70.0, 3, "k2")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn cancel_stops_at_the_current_point_and_the_stop_is_the_new_start() {
    let w = world(6.0, |state| {
        state.map.regions.iter_mut().for_each(|r| r.danger = 0);
        state.map.routes.iter_mut().for_each(|r| r.danger = 0);
    });
    act(&w.app, to_point(36.0, 70.0, 1, "k1")).await;
    w.time.advance_seconds(100);
    let (status, body) = act(&w.app, cancel(2, "k2")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["game_start_seconds"], Value::Null);
    let snap = snapshot(&w.app).await;
    assert_eq!(snap["movement"], Value::Null);
    let position = &snap["character"]["position"];
    assert_eq!(position["type"], "at_point");
    let stopped = position["point"].clone();
    assert!(stopped["x"].as_f64().unwrap() > 30.0);

    // 취소 뒤 시간이 흘러도 도착하지 않고, 새 경로는 멈춘 지점에서 시작한다.
    w.time.advance_seconds(100_000);
    // 세력 틱이 버전을 올려도 이동은 도착하지 않고 위치는 멈춘 지점 그대로다.
    let later = snapshot(&w.app).await;
    assert_eq!(later["character"]["position"]["point"], stopped);
    assert_eq!(later["movement"], Value::Null);
    let version = later["state_version"].as_u64().unwrap();
    let (_, preview) = get(&w.app, "/worlds/dev/path_preview?x=30&y=70").await;
    assert_eq!(preview["path"]["points"][0], stopped);
    let (status, _) = act(&w.app, to_point(30.0, 70.0, version, "k3")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn encounter_stops_at_the_checkpoint_point_using_the_region_danger() {
    // 도로 밖(지역 위험도 10 → 확정 조우), 배율 600: 실제 1 초 = 게임 10 분.
    let w = world(600.0, |state| {
        state.map.regions.iter_mut().for_each(|r| r.danger = 10);
    });
    act(&w.app, to_point(36.0, 70.0, 1, "k1")).await;
    w.time.advance_seconds(1);
    let snap = snapshot(&w.app).await;
    assert_eq!(snap["movement"], Value::Null);
    assert!(snap["encounter"].is_object());
    assert_eq!(snap["state_version"], 3);
    let stopped = &snap["character"]["position"];
    assert_eq!(stopped["type"], "at_point");
    // 10분 만큼 간 지점: 출발(30,70)에서 오른쪽으로 0.7 × 4 km/h × 1/6 h ≈ 0.47 km.
    let x = stopped["point"]["x"].as_f64().unwrap();
    assert!((x - 30.0 - 0.7 * 4.0 / 6.0).abs() < 0.05, "x = {x}");
}

#[tokio::test]
async fn on_the_road_the_route_danger_decides_the_encounter() {
    // 지역은 안전하지만 도로(경로 위험도 10)를 따라 가면 첫 판정에서 조우한다.
    let w = world(600.0, |state| {
        state.map.regions.iter_mut().for_each(|r| r.danger = 0);
        state.map.routes[0].danger = 10;
    });
    act(&w.app, to_point(30.0, 64.0, 1, "k1")).await;
    w.time.advance_seconds(1);
    let snap = snapshot(&w.app).await;
    assert!(snap["encounter"].is_object());
    assert_eq!(snap["character"]["position"]["type"], "at_point");
}

#[tokio::test]
async fn rejections_keep_state_and_replays_return_the_first_response() {
    let w = world(6.0, |state| {
        state.map.regions.iter_mut().for_each(|r| r.danger = 0);
    });
    let (status, body) = act(&w.app, to_point(48.5, 80.5, 1, "k1")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "UNREACHABLE");
    assert_eq!(body["state_version"], 1);
    let (status, body) = act(
        &w.app,
        json!({"action_id": "move_to_point",
        "expected_state_version": 1, "idempotency_key": "k2"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "INVALID_ACTION");
    let (status, body) = act(&w.app, to_point(36.0, 70.0, 7, "k3")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "STALE_STATE_VERSION");

    let first = act(&w.app, to_point(36.0, 70.0, 1, "k4")).await;
    let again = act(&w.app, to_point(36.0, 70.0, 1, "k4")).await;
    assert_eq!(first, again);
}

#[tokio::test]
async fn a_new_point_move_while_moving_replaces_the_move_in_one_action() {
    let w = world(6.0, |state| {
        state.map.regions.iter_mut().for_each(|r| r.danger = 0);
        state.map.routes.iter_mut().for_each(|r| r.danger = 0);
    });
    act(&w.app, to_point(36.0, 70.0, 1, "k1")).await;
    w.time.advance_seconds(100);
    let here = snapshot(&w.app).await["movement"]["point"].clone();
    // 이동 중 미리보기도 된다 (지금 보간 지점에서 출발).
    let (status, preview) = get(&w.app, "/worlds/dev/path_preview?x=30&y=64").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["path"]["points"][0], here);
    let (status, body) = act(&w.app, to_point(30.0, 64.0, 2, "k2")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let snap = snapshot(&w.app).await;
    assert_eq!(snap["state_version"], 3);
    assert_eq!(snap["seq"], 2);
    assert_eq!(snap["movement"]["path"]["points"][0], here);
    assert_eq!(snap["character"]["position"]["type"], "on_path");
    let (_, events) = get(&w.app, "/worlds/dev/events").await;
    let list = events["events"].as_array().unwrap();
    // 취소 이벤트 없이 `move_started` 둘뿐이고 뒤의 것이 재지정이다.
    let kinds: Vec<_> = list.iter().map(|e| e["kind"].clone()).collect();
    assert_eq!(kinds, vec![json!("move_started"), json!("move_started")]);
    let redirected = list
        .iter()
        .filter(|e| e["payload"]["redirected"] == true)
        .count();
    assert_eq!(redirected, 1);
}

#[tokio::test]
async fn point_move_ignores_client_time_and_is_deterministic() {
    async fn run() -> Value {
        let w = world(600.0, |_| {});
        let mut body = to_point(36.0, 70.0, 1, "k1");
        body["clock"] = json!({"game_time_seconds": 1});
        act(&w.app, body).await;
        w.time.advance_seconds(5);
        snapshot(&w.app).await["character"]["position"].clone()
    }
    assert_eq!(run().await, run().await);
}

#[tokio::test]
async fn location_moves_run_on_the_same_path_machinery() {
    let w = world(6.0, |state| {
        state.map.routes.iter_mut().for_each(|r| r.danger = 0);
    });
    act(
        &w.app,
        json!({"action_id": "move_to_location", "target_id": "north_forest",
               "expected_state_version": 1, "idempotency_key": "k1"}),
    )
    .await;
    let snap = snapshot(&w.app).await;
    assert_eq!(snap["movement"]["to"], "north_forest");
    assert_eq!(snap["movement"]["path"]["total_seconds"], 9000);
    // 장소 좌표를 지점으로 가서 닿으면 그 장소에 도착한 것이다 (노선 이동을 이어 갈 수 있다).
    w.time.advance_seconds(1500);
    assert_eq!(
        snapshot(&w.app).await["character"]["position"]["location"],
        "north_forest"
    );
    let (_, body) = act(&w.app, to_point(30.0, 70.0, 3, "k2")).await;
    assert_eq!(body["status"], "accepted");
}

#[tokio::test]
async fn run_over_http_previews_moves_toggles_and_reports_stamina() {
    let w = world(6.0, |_| {});
    let walk = get(&w.app, "/worlds/dev/path_preview?x=30&y=64").await.1;
    let (status, run) = get(&w.app, "/worlds/dev/path_preview?x=30&y=64&mode=run").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(run["path"]["mode"], "run");
    assert!(
        run["path"]["total_seconds"].as_u64().unwrap()
            < walk["path"]["total_seconds"].as_u64().unwrap()
    );
    assert_eq!(snapshot(&w.app).await["state_version"], 1);
    let start = snapshot(&w.app).await;
    assert_eq!(
        start["character"]["stamina"],
        json!({"current": 125, "max": 125})
    );
    // 걷기로 출발해 이동 중에 달리기를 켠다: 같은 경로, 더 이른 도착.
    let (status, accepted) = act(&w.app, to_point(30.0, 64.0, 1, "go")).await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    let walking_end = accepted["game_end_seconds"].as_u64().unwrap();
    w.time.advance_seconds(60);
    let (status, toggled) = act(
        &w.app,
        json!({"action_id": "set_move_mode", "mode": "run",
               "expected_state_version": 2, "idempotency_key": "toggle"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{toggled}");
    assert!(toggled["game_end_seconds"].as_u64().unwrap() < walking_end);
    let moving = snapshot(&w.app).await;
    assert_eq!(moving["movement"]["mode"], "run");
    assert_eq!(moving["state_version"], 3);
    // 이동 중이 아니면 거절한다.
    w.time.advance_seconds(3_000);
    let done = snapshot(&w.app).await;
    assert_eq!(done["movement"], Value::Null);
    assert_eq!(done["character"]["stamina"]["max"], 125);
    let (status, rejected) = act(
        &w.app,
        json!({"action_id": "set_move_mode", "mode": "walk",
               "expected_state_version": done["state_version"], "idempotency_key": "late"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(rejected["code"], "INVALID_ACTION");
}

#[tokio::test]
async fn the_allocation_preview_route_lists_four_stats_and_changes_nothing() {
    let w = world(6.0, |_| {});
    let before = snapshot(&w.app).await;
    let (status, body) = get(&w.app, "/worlds/dev/allocation_preview").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["stats"].as_array().unwrap().len(), 4);
    assert_eq!(body["stats"][0]["attributes"].as_array().unwrap().len(), 9);
    assert_eq!(body["state_version"], before["state_version"]);
    assert_eq!(snapshot(&w.app).await, before);
}
