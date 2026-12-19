//! 채팅 HTTP·WebSocket 통합 시험 (D-192·D-193 A): 보내기·기록·차단·신고, 운영자 음소거·감사, 같은 소켓으로 받는 `chat_message`.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::mem::take;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::header::HeaderMap;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use living_world_domain::EntityId;
use living_world_domain::ids::AccountId;
use living_world_domain::time::GameTime;
use living_world_protocol::ErrorCode;
use living_world_storage::{AdminAuditStore, MemoryStorage};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::FrozenClock;
use world_engine::world::{
    Caller, DEV_WORLD_ID, Personal, Roster, SessionResolver, WorldError, WorldStore, builtin_state,
};

const ADMIN: &str = "admin-secret";
const IDS: [u64; 2] = [1_000_001, 1_000_002];
const NAMES: [&str; 2] = ["가온", "나래"];

/// 시험용 세션: `x-test-account` 헤더가 계정이다.
#[derive(Debug)]
struct HeaderSessions;

#[async_trait]
impl SessionResolver for HeaderSessions {
    async fn resolve(&self, headers: &HeaderMap) -> Result<Caller, WorldError> {
        Ok(headers
            .get("x-test-account")
            .and_then(|value| value.to_str().ok())
            .map_or(Caller::Legacy, |account| {
                Caller::Account(AccountId::new(account))
            }))
    }
}

struct Rig {
    app: Router,
    state: AppState,
    storage: Arc<MemoryStorage>,
}

impl Rig {
    async fn call(
        &self,
        method: Method,
        path: &str,
        who: Option<usize>,
        admin: bool,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(who) = who {
            request = request.header("x-test-account", format!("acct-{who}"));
        }
        if admin {
            request = request.header(header::AUTHORIZATION, format!("Bearer {ADMIN}"));
        }
        let body = body.map_or_else(Body::empty, |value| {
            request = take(&mut request).header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        });
        let response = self
            .app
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

    async fn say(&self, who: usize, text: &str) -> (StatusCode, Value) {
        self.call(
            Method::POST,
            "/worlds/dev/chat",
            Some(who),
            false,
            Some(json!({"channel": "region", "text": text})),
        )
        .await
    }

    async fn history(&self, who: usize) -> Vec<String> {
        let (status, body) = self
            .call(
                Method::GET,
                "/worlds/dev/chat?channel=region",
                Some(who),
                false,
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["text"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn rig() -> Rig {
    let mut world = builtin_state().unwrap();
    world.character.id = EntityId(IDS[0]);
    world.character.name = NAMES[0].into();
    world.roster = Roster::new(IDS[0]);
    world
        .roster
        .set_owner(IDS[0], Some(AccountId::new("acct-0")));
    let mut other = builtin_state().unwrap();
    other.character.id = EntityId(IDS[1]);
    other.character.name = NAMES[1].into();
    assert!(world.admit(Personal::of(other), Some(AccountId::new("acct-1"))));
    let clock = Arc::new(FrozenClock::new(GameTime(63_189_600)));
    let worlds = HashMap::from([(DEV_WORLD_ID.to_owned(), WorldStore::spawn(world))]);
    let storage = Arc::new(MemoryStorage::new());
    let mut state = AppState::new(worlds, clock)
        .with_sessions(Arc::new(HeaderSessions))
        .with_chat_store(storage.clone());
    state.set_admin_token(Some(ADMIN.into()));
    Rig {
        app: world_engine::router(state.clone()),
        state,
        storage,
    }
}

#[tokio::test]
async fn send_history_and_a_report_reach_the_admin_list_without_any_automatic_action() {
    let rig = rig();
    let (status, sent) = rig.say(0, "안녕하세요").await;
    assert_eq!(status, StatusCode::OK);
    let message = &sent["message"];
    assert_eq!(message["channel"], "region");
    assert_eq!(message["sender"]["name"], NAMES[0]);
    assert!(message["sent_at_ms"].is_u64());
    assert_eq!(rig.history(1).await, ["안녕하세요"]);

    let report = json!({"channel": "region", "message_id": message["id"], "reason": "광고"});
    let (status, accepted) = rig
        .call(
            Method::POST,
            "/worlds/dev/reports",
            Some(1),
            false,
            Some(report.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // 같은 글을 되풀이해 신고해도 같은 번호다. 신고만으로는 아무도 막히지 않는다.
    let (_, again) = rig
        .call(
            Method::POST,
            "/worlds/dev/reports",
            Some(1),
            false,
            Some(report),
        )
        .await;
    assert_eq!(again["report_id"], accepted["report_id"]);
    assert_eq!(rig.say(0, "또 한마디").await.0, StatusCode::OK);

    // 운영자만 목록을 본다.
    let list = |admin| rig.call(Method::GET, "/admin/chat/reports", None, admin, None);
    assert_eq!(list(false).await.0, StatusCode::UNAUTHORIZED);
    let (status, body) = list(true).await;
    assert_eq!(status, StatusCode::OK);
    let reports = body["reports"].as_array().unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0]["reporter"]["character_id"], IDS[1]);
    assert_eq!(reports[0]["reporter"]["account_id"], "acct-1");
    assert_eq!(reports[0]["target_character_id"], IDS[0]);
    assert_eq!(reports[0]["message"]["text"], "안녕하세요");
    assert_eq!(reports[0]["reason"], "광고");
    assert_eq!(reports[0]["channel"], "region");

    // 내 글·없는 글·사유 없는 신고는 거절한다.
    for (who, id, reason) in [
        (0, message["id"].clone(), "x"),
        (1, json!(1), "x"),
        (1, message["id"].clone(), " "),
    ] {
        let (status, body) = rig
            .call(
                Method::POST,
                "/worlds/dev/reports",
                Some(who),
                false,
                Some(json!({"channel": "region", "message_id": id, "reason": reason})),
            )
            .await;
        assert!(status.is_client_error(), "{body}");
    }
}

#[tokio::test]
async fn an_operator_mute_blocks_sending_with_a_clear_error_and_is_audited() {
    let rig = rig();
    let path = format!("/admin/chat/mutes/{}", IDS[0]);
    // 토큰 없이는 못 한다. 없는 캐릭터는 404, 기간 0·사유 없음은 400.
    let put = |body| rig.call(Method::PUT, &path, None, true, Some(body));
    assert_eq!(
        rig.call(
            Method::PUT,
            &path,
            None,
            false,
            Some(json!({"reason": "x"}))
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(put(json!({"reason": " "})).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        put(json!({"reason": "x", "duration_seconds": 0})).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        rig.call(
            Method::PUT,
            "/admin/chat/mutes/999",
            None,
            true,
            Some(json!({"reason": "x"}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    let (status, mute) = put(json!({"duration_seconds": 3600, "reason": "도배"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mute["kind"], "mute");
    assert_eq!(mute["active"], true);
    let (status, error) = rig.say(0, "x").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        error["code"],
        serde_json::to_value(ErrorCode::ChatMuted).unwrap()
    );
    assert!(error["message"].as_str().unwrap().contains("도배"));
    // 다른 사람은 그대로 쓴다. 정지로 바꾸면 기간이 없다.
    assert_eq!(rig.say(1, "나는 가능").await.0, StatusCode::OK);
    let (_, suspend) = put(json!({"kind": "suspend", "reason": "욕설"})).await;
    assert_eq!(suspend["kind"], "suspend");
    assert!(suspend["until_ms"].is_null());
    let (_, listed) = rig
        .call(Method::GET, "/admin/chat/mutes", None, true, None)
        .await;
    assert_eq!(listed["mutes"].as_array().unwrap().len(), 1);

    // 해제하면 다시 쓸 수 있고, 걸려 있지 않은 것을 풀면 404.
    let clear = || rig.call(Method::DELETE, &path, None, true, None);
    assert_eq!(clear().await.0, StatusCode::OK);
    assert_eq!(rig.say(0, "돌아왔다").await.0, StatusCode::OK);
    assert_eq!(clear().await.0, StatusCode::NOT_FOUND);

    // 설정·해제는 모두 감사 기록에 남는다 (토큰은 없다).
    let audit = rig.storage.audit_entries(DEV_WORLD_ID, 10).await.unwrap();
    let actions: Vec<&str> = audit.iter().map(|entry| entry.action.as_str()).collect();
    assert_eq!(
        actions,
        ["chat_unmute", "chat_unmute", "chat_mute", "chat_mute"]
    );
    assert!(
        audit
            .iter()
            .all(|entry| !entry.detail.to_string().contains(ADMIN))
    );
    assert_eq!(audit[3].subject, IDS[0].to_string());
    assert_eq!(audit[3].detail["reason"], "도배");
}

#[tokio::test]
async fn blocks_are_stored_and_filter_for_the_blocker_only() {
    let rig = rig();
    let block = json!({"character_id": IDS[0]});
    let (status, list) = rig
        .call(
            Method::POST,
            "/worlds/dev/blocks",
            Some(1),
            false,
            Some(block.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["blocked"], json!([IDS[0]]));
    // 되풀이해도 같고, 저장소에도 한 줄이다.
    rig.call(
        Method::POST,
        "/worlds/dev/blocks",
        Some(1),
        false,
        Some(block),
    )
    .await;
    use living_world_storage::ChatStore;
    assert_eq!(
        rig.storage.chat_blocks(DEV_WORLD_ID).await.unwrap().len(),
        1
    );

    rig.say(0, "차단당한 말").await;
    rig.say(1, "내 말").await;
    assert!(!rig.history(1).await.contains(&"차단당한 말".to_owned()));
    assert!(rig.history(0).await.contains(&"내 말".to_owned()));

    // 나를 차단하거나 없는 캐릭터를 차단할 수 없다.
    for target in [IDS[1], 4242] {
        let (status, _) = rig
            .call(
                Method::POST,
                "/worlds/dev/blocks",
                Some(1),
                false,
                Some(json!({"character_id": target})),
            )
            .await;
        assert!(status.is_client_error());
    }
    let path = format!("/worlds/dev/blocks/{}", IDS[0]);
    let (status, list) = rig.call(Method::DELETE, &path, Some(1), false, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["blocked"], json!([]));
    assert!(rig.history(1).await.contains(&"차단당한 말".to_owned()));
}

#[tokio::test]
async fn a_message_arrives_on_the_socket_as_a_non_versioned_chat_message() {
    let rig = rig();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, rig.app.clone()).into_future());
    let mut request = format!("ws://{addr}/worlds/dev/ws")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("x-test-account", "acct-1".parse().unwrap());
    let (mut socket, _) = connect_async(request).await.unwrap();
    // 시작 스냅샷을 기다린 뒤에 보낸다 (구독이 시작된 뒤여야 한다).
    let first = timeout(Duration::from_secs(5), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(first.to_text().unwrap().contains("snapshot"));

    assert_eq!(rig.say(0, "소켓으로 간다").await.0, StatusCode::OK);
    let frame = loop {
        let message = timeout(Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let Ok(text) = message.to_text() else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        if value["kind"] == "chat_message" {
            break value;
        }
    };
    assert_eq!(frame["payload"]["text"], "소켓으로 간다");
    assert_eq!(frame["payload"]["sender"]["character_id"], IDS[0]);
    assert!(frame.get("seq").is_none() && frame.get("state_version").is_none());
    let _ = &rig.state;
}
