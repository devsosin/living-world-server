//! 계정·세션 통합 테스트 (D-182 A): 게스트 발급 → 세션으로 월드 호출 → 복구 → 로그아웃, 세션 없는 호출자와 claim 이행,
//! 브라우저 WebSocket 하위 프로토콜. 실제 라우터를 `oneshot` 으로, 소켓은 실제 TCP 로 부른다.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use living_world_domain::time::GameTime;
use living_world_storage::{CharacterRecord, MemoryStorage, PersistedWorld, WorldStorage};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::FrozenClock;
use world_engine::world::{DEV_WORLD_ID, SignupPolicy};

const START: u64 = 63_189_600;
const ADMIN: &str = "test-admin-token";

struct Rig {
    app: AppState,
    router: Router,
}

async fn rig() -> Rig {
    let clock = Arc::new(FrozenClock::new(GameTime(START)));
    let mut app = AppState::dev(clock).unwrap();
    app.set_admin_token(Some(ADMIN.to_owned()));
    let router = world_engine::router(app.clone());
    Rig { app, router }
}

async fn call(
    router: &Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(json) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = router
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

async fn guest(rig: &Rig) -> Value {
    let (status, body) = call(&rig.router, Method::POST, "/auth/guest", None, None).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap()
}

#[tokio::test]
async fn guest_flow_issues_a_session_and_a_recovery_code_that_restores_the_account() {
    let rig = rig().await;
    let created = guest(&rig).await;
    let (account, token, code) = (
        text(&created, "account_id"),
        text(&created, "session_token"),
        text(&created, "recovery_code"),
    );
    assert!(created["expires_at_ms"].as_u64().unwrap() > 0);

    let (status, grant) = call(
        &rig.router,
        Method::POST,
        "/api/auth/recover",
        None,
        Some(json!({"recovery_code": code.to_lowercase()})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{grant}");
    assert_eq!(text(&grant, "account_id"), account);
    assert!(
        grant.get("recovery_code").is_none(),
        "복구 코드는 처음 한 번만 보인다"
    );
    let second = text(&grant, "session_token").to_owned();
    assert_ne!(second, token);

    let (status, _) = call(&rig.router, Method::POST, "/auth/logout", Some(token), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = call(
        &rig.router,
        Method::GET,
        "/worlds/dev/snapshot",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "UNAUTHENTICATED");
    let (status, _) = call(
        &rig.router,
        Method::GET,
        "/worlds/dev/snapshot",
        Some(&second),
        None,
    )
    .await;
    assert_ne!(status, StatusCode::UNAUTHORIZED, "다른 세션은 그대로 산다");
}

#[tokio::test]
async fn wrong_recovery_code_and_bad_logout_are_unauthorized() {
    let rig = rig().await;
    let (status, body) = call(
        &rig.router,
        Method::POST,
        "/auth/recover",
        None,
        Some(json!({"recovery_code": "0000000000-0000000000-0000000000"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "UNAUTHENTICATED");
    let (status, _) = call(&rig.router, Method::POST, "/auth/logout", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(
        &rig.router,
        Method::POST,
        "/auth/logout",
        Some("not-a-session"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn guest_creation_returns_429_after_too_many_attempts_from_one_address() {
    let rig = rig().await;
    let mut last = StatusCode::CREATED;
    for _ in 0..12 {
        last = call(&rig.router, Method::POST, "/auth/guest", None, None)
            .await
            .0;
        if last != StatusCode::CREATED {
            break;
        }
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

/// 영속 모드가 시작할 때 맞춰 놓는 상태: 소유 없는 기본 캐릭터가 저장소에도 있다.
async fn persist_primary(rig: &mut Rig) -> u64 {
    let (_, snapshot) = call(&rig.router, Method::GET, "/worlds/dev/snapshot", None, None).await;
    let character = snapshot["character"]["id"].as_u64().unwrap();
    let storage = Arc::new(MemoryStorage::new());
    let saved = PersistedWorld {
        last_seq: 0,
        state_version: 1,
        game_time: 0,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 0,
        state: json!({}),
        jobs: vec![],
        roamers: vec![],
        factions: vec![],
        territories: vec![],
        incidents: vec![],
        characters: vec![CharacterRecord {
            character_id: character,
            doc: json!({}),
            owner: None,
        }],
    };
    storage.commit(DEV_WORLD_ID, &[], &saved).await.unwrap();
    rig.app = rig.app.clone().with_characters(storage);
    rig.router = world_engine::router(rig.app.clone());
    character
}

#[tokio::test]
async fn unowned_characters_stay_with_legacy_callers_until_claimed_by_an_account() {
    let mut rig = rig().await;
    let character = persist_primary(&mut rig).await;
    let created = guest(&rig).await;
    let (account, token) = (
        text(&created, "account_id"),
        text(&created, "session_token"),
    );

    // 세션 없는 호출자(8701 소유자 클라이언트)는 소유 없는 캐릭터를 그대로 쓴다.
    let (status, _) = call(&rig.router, Method::GET, "/worlds/dev/snapshot", None, None).await;
    assert_eq!(status, StatusCode::OK);
    // 계정은 아직 캐릭터가 없고 남의 것(소유 없음)은 못 만진다.
    let (status, _) = call(
        &rig.router,
        Method::GET,
        "/worlds/dev/snapshot",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, claimed) = call(
        &rig.router,
        Method::POST,
        &format!("/admin/accounts/{account}/claim-character"),
        Some(ADMIN),
        Some(json!({"character_id": character})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{claimed}");

    let (status, _) = call(
        &rig.router,
        Method::GET,
        "/worlds/dev/snapshot",
        Some(token),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "묶은 뒤에는 그 계정의 세션이 캐릭터를 쓴다"
    );
    let (status, _) = call(&rig.router, Method::GET, "/worlds/dev/snapshot", None, None).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "묶은 뒤에는 세션 없는 호출자가 쓸 수 없다"
    );
}

#[tokio::test]
async fn a_browser_websocket_authenticates_through_the_bearer_subprotocol() {
    let mut rig = rig().await;
    let character = persist_primary(&mut rig).await;
    let created = guest(&rig).await;
    let (account, token) = (
        text(&created, "account_id"),
        text(&created, "session_token"),
    );
    call(
        &rig.router,
        Method::POST,
        &format!("/admin/accounts/{account}/claim-character"),
        Some(ADMIN),
        Some(json!({"character_id": character})),
    )
    .await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, rig.router.clone()).into_future());

    let connect = |protocol: String| async move {
        let mut request = format!("ws://{addr}/worlds/dev/ws")
            .into_client_request()
            .unwrap();
        request.headers_mut().insert(
            "sec-websocket-protocol",
            HeaderValue::from_str(&protocol).unwrap(),
        );
        connect_async(request).await
    };

    let (mut socket, response) = connect(format!("bearer.{token}")).await.unwrap();
    assert_eq!(
        response.headers()["sec-websocket-protocol"],
        format!("bearer.{token}").as_str(),
        "브라우저는 내민 프로토콜이 그대로 돌아와야 연결을 받아들인다"
    );
    let first = socket.next().await.unwrap().unwrap();
    assert!(first.is_text(), "스냅샷이 온다");

    assert!(
        connect("bearer.wrong".to_owned()).await.is_err(),
        "틀린 토큰은 업그레이드 전에 401 로 막힌다"
    );
}

async fn signup(rig: &Rig, token: &str, name: &str) -> (StatusCode, Value) {
    call(
        &rig.router,
        Method::POST,
        "/characters",
        Some(token),
        Some(json!({"name": name})),
    )
    .await
}

#[tokio::test]
async fn signup_and_me_require_a_session() {
    let rig = rig().await;
    let (status, body) = signup_without_session(&rig).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let (status, _) = call(&rig.router, Method::GET, "/me", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

async fn signup_without_session(rig: &Rig) -> (StatusCode, Value) {
    call(
        &rig.router,
        Method::POST,
        "/api/characters",
        None,
        Some(json!({"name": "손님"})),
    )
    .await
}

#[tokio::test]
async fn a_guest_signs_up_one_fresh_character_and_plays_it_without_touching_the_legacy_one() {
    let rig = rig().await;
    let (_, original) = call(&rig.router, Method::GET, "/worlds/dev/snapshot", None, None).await;
    let created = guest(&rig).await;
    let token = text(&created, "session_token");

    let (status, me) = call(&rig.router, Method::GET, "/me", Some(token), None).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["account_id"], created["account_id"]);
    assert_eq!(me["characters"], json!([]));
    assert_eq!(me["can_create_character"], true);

    let (status, made) = signup(&rig, token, "  신입  ").await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let brief = &made["character"];
    assert_eq!(brief["name"], "신입");
    let id = brief["character_id"].as_u64().unwrap();
    assert_ne!(Some(id), original["character"]["id"].as_u64());

    let (_, me) = call(&rig.router, Method::GET, "/me", Some(token), None).await;
    assert_eq!(me["characters"], json!([brief]));
    assert_eq!(me["can_create_character"], false);

    // 새 캐릭터는 시작 상태 그대로, 세션 없는 호출자의 캐릭터는 그대로다.
    let request = Request::get("/worlds/dev/snapshot")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header("x-character-id", id.to_string())
        .body(Body::empty())
        .unwrap();
    let response = rig.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let mine: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(mine["character"]["name"], "신입");
    assert_eq!(
        mine["character"]["position"],
        original["character"]["position"]
    );
    assert_eq!(mine["state_version"], 1);
    let (_, still) = call(&rig.router, Method::GET, "/worlds/dev/snapshot", None, None).await;
    assert_eq!(still["character"], original["character"]);

    // 계정당 하나.
    let (status, again) = signup(&rig, token, "둘째").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{again}");
    assert_eq!(again["code"], "INVALID_ACTION");
}

#[tokio::test]
async fn signup_rejects_bad_and_taken_names_and_respects_the_switch_and_the_cap() {
    let rig = rig().await;
    let (a, b) = (guest(&rig).await, guest(&rig).await);
    let (ta, tb) = (text(&a, "session_token"), text(&b, "session_token"));

    for bad in ["", "   ", "열일곱글자열일곱글자열일곱글자열일곱글자"] {
        let (status, body) = signup(&rig, ta, bad).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
    }
    assert_eq!(signup(&rig, ta, "같은이름").await.0, StatusCode::CREATED);
    let (status, body) = signup(&rig, tb, "같은이름").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    rig.app
        .set_signup(SignupPolicy {
            open: false,
            max_players: 50,
        })
        .await
        .unwrap();
    let (status, body) = signup(&rig, tb, "다른이름").await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("SIGNUP_CLOSED"))
    );
    let (_, me) = call(&rig.router, Method::GET, "/me", Some(tb), None).await;
    assert_eq!(me["can_create_character"], false);

    rig.app
        .set_signup(SignupPolicy {
            open: true,
            max_players: 2,
        })
        .await
        .unwrap();
    let (status, body) = signup(&rig, tb, "다른이름").await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("WORLD_FULL"))
    );
}
