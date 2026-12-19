//! 운영 API HTTP 통합 시험 (SRV-78, D-194): 일시정지·재개, 사건 취소, 감사·로그 조회. 모든 경로는 관리자 토큰 뒤에 있다.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::ManualTime;

const ADMIN: &str = "admin-secret";
const SCALE: f64 = 6.0;
/// 게임 6 시간 = 실제 3600 초 (6배속): 세력 틱 한 번 = 첫 사건이 열린다.
const ONE_TICK_REAL_SECONDS: u64 = 3_600;

struct Rig {
    app: AppState,
    router: Router,
    time: Arc<ManualTime>,
}

impl Rig {
    async fn call(
        &self,
        method: Method,
        path: &str,
        admin: bool,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if admin {
            request = request.header(header::AUTHORIZATION, format!("Bearer {ADMIN}"));
        }
        let body = match body {
            Some(value) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn admin(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        self.call(method, path, true, body).await
    }

    async fn snapshot(&self) -> Value {
        self.call(Method::GET, "/worlds/dev/snapshot", false, None)
            .await
            .1
    }

    async fn game_time(&self) -> u64 {
        self.snapshot().await["clock"]["game_time_seconds"]
            .as_u64()
            .unwrap()
    }

    /// 읽기 전용이 아닌 행동 하나 (전술 변경).
    async fn act(&self, version: u64, key: &str) -> (StatusCode, Value) {
        let body = json!({"action_id": "set_tactic", "target_id": "attack",
                          "expected_state_version": version, "idempotency_key": key});
        self.call(Method::POST, "/worlds/dev/actions", false, Some(body))
            .await
    }

    async fn state_version(&self) -> u64 {
        self.snapshot().await["state_version"].as_u64().unwrap()
    }
}

async fn rig() -> Rig {
    let storage = Arc::new(MemoryStorage::new());
    let time = Arc::new(ManualTime::new());
    let world_storage: Arc<dyn WorldStorage> = storage.clone();
    let mut app = world_engine::persisted(world_storage, time.clone(), SCALE, Some(7))
        .await
        .unwrap()
        .with_ops_store(storage.clone())
        .with_chat_store(storage);
    app.set_admin_token(Some(ADMIN.to_owned()));
    Rig {
        router: world_engine::router(app.clone()),
        app,
        time,
    }
}

#[tokio::test]
async fn every_ops_route_needs_the_admin_token() {
    let rig = rig().await;
    for (method, path) in [
        (Method::GET, "/admin/world"),
        (Method::POST, "/admin/world/pause"),
        (Method::POST, "/admin/world/resume"),
        (Method::POST, "/admin/events/evt_1/cancel"),
        (Method::GET, "/admin/audit"),
        (Method::GET, "/admin/logs"),
    ] {
        let (status, body) = rig.call(method, path, false, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(body["error"], "unauthorized");
    }
    // 거절된 호출은 아무것도 바꾸지 않는다.
    let (_, status) = rig.admin(Method::GET, "/admin/world", None).await;
    assert_eq!(status["paused"], false);
}

#[tokio::test]
async fn pause_freezes_the_clock_and_new_actions_and_resume_does_not_catch_up() {
    let rig = rig().await;
    let (status, world) = rig.admin(Method::GET, "/admin/world", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(world["paused"], false);
    let frozen_at = rig.game_time().await;

    let (status, body) = rig
        .admin(
            Method::POST,
            "/admin/world/pause",
            Some(json!({"reason": "  점검  "})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["paused"], true);
    assert!(body["changed_at_ms"].is_u64());
    // 이미 멈춰 있으면 409 이고 아무것도 더 쓰지 않는다.
    let (status, body) = rig.admin(Method::POST, "/admin/world/pause", None).await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::CONFLICT, &json!("already_paused"))
    );

    // 실제 시간이 한 시간 흘러도 게임 시각은 그대로이고, 예약 작업(세력 틱)은 일어나지 않는다. 읽기는 된다.
    let version = rig.state_version().await;
    rig.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    assert_eq!(rig.game_time().await, frozen_at);
    assert_eq!(rig.state_version().await, version);
    let (_, world) = rig.admin(Method::GET, "/admin/world", None).await;
    assert_eq!(world["paused"], true);
    assert_eq!(world["game_time"], frozen_at);

    // 새 행동·채팅은 WORLD_PAUSED (422).
    let (status, body) = rig.act(version, "k-paused").await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("WORLD_PAUSED"))
    );
    let chat = json!({"channel": "region", "text": "안녕"});
    let (status, body) = rig
        .call(Method::POST, "/worlds/dev/chat", false, Some(chat))
        .await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("WORLD_PAUSED"))
    );

    // 재개하면 멈춘 자리에서 이어진다: 멈춘 한 시간을 따라잡지 않는다.
    let (status, body) = rig.admin(Method::POST, "/admin/world/resume", None).await;
    assert_eq!((status, &body["paused"]), (StatusCode::OK, &json!(false)));
    assert_eq!(rig.game_time().await, frozen_at);
    rig.time.advance_seconds(600);
    assert_eq!(rig.game_time().await, frozen_at + 3_600);
    let (status, _) = rig.act(rig.state_version().await, "k-running").await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = rig.admin(Method::POST, "/admin/world/resume", None).await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::CONFLICT, &json!("not_paused"))
    );

    // 감사: 바뀐 두 번만 남고 (거절된 중복 호출은 없다), 사유는 다듬어 담고 토큰은 없다.
    let (_, audit) = rig.admin(Method::GET, "/admin/audit", None).await;
    let entries = audit["entries"].as_array().unwrap();
    let actions: Vec<_> = entries
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["world_resume", "world_pause"]);
    assert_eq!(entries[1]["detail"]["reason"], "점검");
    assert!(!audit.to_string().contains(ADMIN));
}

#[tokio::test]
async fn pause_rejects_a_too_long_reason() {
    let rig = rig().await;
    let reason = "가".repeat(201);
    let (status, body) = rig
        .admin(
            Method::POST,
            "/admin/world/pause",
            Some(json!({ "reason": reason })),
        )
        .await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::BAD_REQUEST, &json!("bad_reason"))
    );
    let (_, world) = rig.admin(Method::GET, "/admin/world", None).await;
    assert_eq!(world["paused"], false);
}

#[tokio::test]
async fn cancel_event_closes_an_open_event_without_a_result_and_audits_it() {
    let rig = rig().await;
    rig.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    let opened = rig.snapshot().await;
    let event = opened["world"]["events"][0].clone();
    assert_eq!(event["state"], "active");
    let id = event["id"].as_str().unwrap().to_owned();

    let path = format!("/admin/events/{id}/cancel");
    let (status, body) = rig
        .admin(Method::POST, &path, Some(json!({"reason": "잘못 열림"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["event_id"], id);
    assert_eq!(body["previous_state"], "active");
    assert_eq!(body["state"], "cancelled");

    // 월드 요약에서 사라지고(취소는 공개하지 않는다), 기록에는 취소 상태의 갱신 이벤트가 남는다.
    let after = rig.snapshot().await;
    assert!(
        after["world"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["id"] != json!(id))
    );
    let (_, page) = rig
        .call(Method::GET, "/worlds/dev/events?limit=20", false, None)
        .await;
    assert!(page["events"].as_array().unwrap().iter().any(|e| {
        e["kind"] == "world_event_updated" && e["payload"]["event"]["state"] == "cancelled"
    }));

    // 다시 취소하면 409, 없는 사건은 404. 둘 다 감사에 쓰지 않는다.
    let (status, body) = rig.admin(Method::POST, &path, None).await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::CONFLICT, &json!("already_ended"))
    );
    let (status, _) = rig
        .admin(Method::POST, "/admin/events/evt_999/cancel", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, audit) = rig
        .admin(Method::GET, "/admin/audit?action=event_cancel", None)
        .await;
    let entries = audit["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["subject"], id);
    assert_eq!(entries[0]["detail"]["previous_state"], "active");
    assert_eq!(entries[0]["detail"]["reason"], "잘못 열림");
}

#[tokio::test]
async fn audit_is_paged_and_filtered_by_kind_character_and_time() {
    let rig = rig().await;
    let character = rig.snapshot().await["character"]["id"].as_u64().unwrap();
    rig.admin(Method::POST, "/admin/world/pause", None).await;
    rig.admin(Method::POST, "/admin/world/resume", None).await;
    let mute = format!("/admin/chat/mutes/{character}");
    let (status, _) = rig
        .admin(Method::PUT, &mute, Some(json!({"reason": "도배"})))
        .await;
    assert_eq!(status, StatusCode::OK);

    // 페이지: 한 줄씩 최신 순, 마지막 쪽에는 다음이 없다.
    let (_, first) = rig.admin(Method::GET, "/admin/audit?limit=1", None).await;
    assert_eq!(first["entries"][0]["action"], "chat_mute");
    let cursor = first["next_before_id"].as_u64().unwrap();
    let (_, second) = rig
        .admin(
            Method::GET,
            &format!("/admin/audit?limit=1&before_id={cursor}"),
            None,
        )
        .await;
    assert_eq!(second["entries"][0]["action"], "world_resume");
    let (_, all) = rig.admin(Method::GET, "/admin/audit?limit=10", None).await;
    assert_eq!(all["entries"].as_array().unwrap().len(), 3);
    assert_eq!(all["next_before_id"], Value::Null);

    // 종류·캐릭터 필터.
    let (_, by_action) = rig
        .admin(Method::GET, "/admin/audit?action=world_pause", None)
        .await;
    assert_eq!(by_action["entries"].as_array().unwrap().len(), 1);
    let (_, by_character) = rig
        .admin(
            Method::GET,
            &format!("/admin/audit?character_id={character}"),
            None,
        )
        .await;
    assert_eq!(by_character["entries"].as_array().unwrap().len(), 1);
    assert_eq!(by_character["entries"][0]["subject"], character.to_string());
    let (_, nobody) = rig
        .admin(
            Method::GET,
            &format!("/admin/audit?character_id={}", character + 1),
            None,
        )
        .await;
    assert_eq!(nobody["entries"], json!([]));

    // 시간 필터: 지금 이후만 보면 비고, 뒤집힌 구간은 400.
    let (_, future) = rig
        .admin(Method::GET, "/admin/audit?from_ms=99999999999999", None)
        .await;
    assert_eq!(future["entries"], json!([]));
    let (status, body) = rig
        .admin(Method::GET, "/admin/audit?from_ms=10&to_ms=10", None)
        .await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::BAD_REQUEST, &json!("bad_range"))
    );
}

#[tokio::test]
async fn logs_are_paged_and_filtered_by_character_kind_and_time() {
    let rig = rig().await;
    rig.time.advance_seconds(ONE_TICK_REAL_SECONDS);
    let character = rig.snapshot().await["character"]["id"].as_u64().unwrap();
    // 저장 태스크가 쓴 것을 읽는다.
    rig.app.close_persistence().await;

    let (status, all) = rig.admin(Method::GET, "/admin/logs?limit=200", None).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let entries = all["entries"].as_array().unwrap();
    assert!(entries.len() >= 2, "{all}");
    assert_eq!(all["next_before"], Value::Null);
    let first = &entries[0];
    for key in [
        "character_id",
        "seq",
        "at_ms",
        "kind",
        "text",
        "state_version",
        "body",
    ] {
        assert!(first.get(key).is_some(), "{key}");
    }

    // 페이지: 한 줄씩 넘기면 전체와 같은 순서다.
    let mut paged = Vec::new();
    let mut before = None::<String>;
    loop {
        let path = before.as_ref().map_or_else(
            || "/admin/logs?limit=1".to_owned(),
            |cursor| format!("/admin/logs?limit=1&before={cursor}"),
        );
        let (_, page) = rig.admin(Method::GET, &path, None).await;
        paged.extend(page["entries"].as_array().unwrap().iter().cloned());
        match page["next_before"].as_str() {
            Some(next) => before = Some(next.to_owned()),
            None => break,
        }
        assert!(paged.len() <= entries.len() + 1, "페이지가 끝나지 않는다");
    }
    assert_eq!(&paged, entries);

    // 캐릭터·종류·시간 필터.
    let (_, mine) = rig
        .admin(
            Method::GET,
            &format!("/admin/logs?character_id={character}"),
            None,
        )
        .await;
    assert!(!mine["entries"].as_array().unwrap().is_empty());
    let (_, nobody) = rig
        .admin(
            Method::GET,
            &format!("/admin/logs?character_id={}", character + 77),
            None,
        )
        .await;
    assert_eq!(nobody["entries"], json!([]));
    let (_, started) = rig
        .admin(Method::GET, "/admin/logs?kind=world_event_started", None)
        .await;
    let started = started["entries"].as_array().unwrap();
    assert!(!started.is_empty());
    assert!(started.iter().all(|e| e["kind"] == "world_event_started"));
    let (_, future) = rig
        .admin(Method::GET, "/admin/logs?from_ms=99999999999999", None)
        .await;
    assert_eq!(future["entries"], json!([]));
    let (_, past) = rig.admin(Method::GET, "/admin/logs?to_ms=1", None).await;
    assert_eq!(past["entries"], json!([]));

    // 잘못된 조건은 400.
    for (query, code) in [
        ("kind=nonsense", "bad_kind"),
        ("before=abc", "bad_before"),
        ("from_ms=5&to_ms=1", "bad_range"),
    ] {
        let (status, body) = rig
            .admin(Method::GET, &format!("/admin/logs?{query}"), None)
            .await;
        assert_eq!(
            (status, &body["error"]),
            (StatusCode::BAD_REQUEST, &json!(code))
        );
    }
}
