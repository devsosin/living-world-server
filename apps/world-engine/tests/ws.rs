//! WebSocket 통합 테스트: 실제 TCP 소켓에 실제 WebSocket 클라이언트(tokio-tungstenite)로 붙는다.
#![allow(clippy::unwrap_used)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use futures_util::{SinkExt, StreamExt};
use living_world_domain::time::GameTime;
use living_world_protocol::{BattleFrame, BattleId, BattleMessage};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::FrozenClock;

const START: u64 = 63_189_600;
const WAIT: Duration = Duration::from_secs(5);

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Server {
    state: AppState,
    app: Router,
    addr: SocketAddr,
    next: u64,
}

impl Server {
    async fn start() -> Server {
        let clock = Arc::new(FrozenClock::new(GameTime(START)));
        let state = AppState::dev(clock).unwrap();
        let app = world_engine::router(state.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(axum::serve(listener, app.clone()).into_future());
        Server {
            state,
            app,
            addr,
            next: 0,
        }
    }

    async fn connect(&self, path: &str) -> Client {
        connect_async(format!("ws://{}{path}", self.addr))
            .await
            .unwrap()
            .0
    }

    /// 행동 하나를 확정해 이벤트 하나를 만든다: 짝수 번째는 이동 시작, 홀수 번째는 취소.
    async fn step(&mut self) {
        let version = 1 + self.next;
        let body = if self.next.is_multiple_of(2) {
            json!({"action_id": "move_to_location", "target_id": "north_forest",
                   "expected_state_version": version, "idempotency_key": format!("k{version}")})
        } else {
            json!({"action_id": "cancel_move", "expected_state_version": version,
                   "idempotency_key": format!("k{version}")})
        };
        let request = Request::post("/worlds/dev/actions")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        self.next += 1;
    }
}

/// 다음 프레임. 주변 갱신(`nearby_updated`, `seq` 없음)은 건너뛴다 (그것을 보는 시험은 `recv_any`).
async fn recv(client: &mut Client) -> Value {
    loop {
        let frame = recv_any(client).await;
        if frame["kind"] != "nearby_updated" {
            return frame;
        }
    }
}

async fn recv_any(client: &mut Client) -> Value {
    loop {
        let message = timeout(WAIT, client.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Message::Text(text) = message {
            return serde_json::from_str(text.as_str()).unwrap();
        }
    }
}

fn seq(frame: &Value) -> u64 {
    frame["seq"].as_u64().unwrap()
}

async fn send_resume(client: &mut Client, from: u64) {
    let message = json!({"type": "resume", "resume_from": from}).to_string();
    client.send(Message::text(message)).await.unwrap();
}

#[tokio::test]
async fn fresh_connection_gets_a_snapshot_then_live_events() {
    let mut server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws").await;
    let snapshot = recv(&mut client).await;
    assert_eq!(snapshot["kind"], "snapshot");
    assert_eq!(snapshot["payload"]["seq"], 0);

    server.step().await;
    let event = recv(&mut client).await;
    assert_eq!(event["kind"], "move_started");
    assert_eq!(seq(&event), 1);
    assert_eq!(event["state_version"], 2);
    assert!(event["payload"].is_object());
}

#[tokio::test]
async fn api_prefixed_path_reaches_the_same_socket() {
    let mut server = Server::start().await;
    let mut client = server.connect("/api/worlds/dev/ws").await;
    assert_eq!(recv(&mut client).await["kind"], "snapshot");
    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 1);
}

#[tokio::test]
async fn resume_message_replays_missed_events_then_continues_without_duplicates() {
    let mut server = Server::start().await;
    for _ in 0..3 {
        server.step().await;
    }
    let mut client = server.connect("/worlds/dev/ws").await;
    send_resume(&mut client, 1).await;
    assert_eq!(seq(&recv(&mut client).await), 2);
    assert_eq!(seq(&recv(&mut client).await), 3);

    server.step().await;
    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 4);
    assert_eq!(seq(&recv(&mut client).await), 5);
}

#[tokio::test]
async fn reconnect_after_a_drop_resumes_from_the_last_seq() {
    let mut server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws").await;
    assert_eq!(recv(&mut client).await["kind"], "snapshot");
    server.step().await;
    let last = seq(&recv(&mut client).await);
    drop(client);

    server.step().await;
    server.step().await;
    let mut client = server
        .connect(&format!("/worlds/dev/ws?resume_from={last}"))
        .await;
    let seqs = [seq(&recv(&mut client).await), seq(&recv(&mut client).await)];
    assert_eq!(seqs, [2, 3]);
    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 4);
}

#[tokio::test]
async fn resume_at_the_latest_seq_replays_nothing() {
    let mut server = Server::start().await;
    server.step().await;
    let mut client = server.connect("/worlds/dev/ws").await;
    send_resume(&mut client, 1).await;
    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 2);
}

#[tokio::test]
async fn a_gap_larger_than_the_replay_buffer_falls_back_to_a_snapshot() {
    let mut server = Server::start().await;
    for _ in 0..502 {
        server.step().await;
    }
    let mut client = server.connect("/worlds/dev/ws").await;
    send_resume(&mut client, 0).await;
    let snapshot = recv(&mut client).await;
    assert_eq!(snapshot["kind"], "snapshot");
    assert_eq!(snapshot["payload"]["seq"], 502);

    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 503);
}

#[tokio::test]
async fn a_client_ahead_of_the_server_gets_a_snapshot() {
    let mut server = Server::start().await;
    server.step().await;
    let mut client = server.connect("/worlds/dev/ws?resume_from=99").await;
    let snapshot = recv(&mut client).await;
    assert_eq!(snapshot["kind"], "snapshot");
    assert_eq!(snapshot["payload"]["seq"], 1);
}

#[tokio::test]
async fn a_new_connection_replaces_the_old_one_for_the_same_character() {
    let mut server = Server::start().await;
    let mut first = server.connect("/worlds/dev/ws?resume_from=0").await;
    let mut second = server.connect("/worlds/dev/ws?resume_from=0").await;
    for _ in 0..20 {
        server.step().await;
    }
    // 새 연결은 모든 이벤트를 순서대로 받는다.
    for expected in 1..=20 {
        assert_eq!(seq(&recv(&mut second).await), expected);
    }
    // 이전 연결은 `session_replaced` 를 받고 4001 로 닫힌다 (그 전에 온 이벤트는 순서를 지킨다).
    let mut last = 0;
    loop {
        match timeout(WAIT, first.next()).await.unwrap() {
            Some(Ok(Message::Text(text))) => {
                let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                match frame["kind"].as_str().unwrap() {
                    "session_replaced" => {
                        assert_eq!(frame["payload"]["code"], "SESSION_REPLACED");
                        assert!(frame.get("seq").is_none());
                    }
                    "nearby_updated" => {}
                    _ => {
                        assert_eq!(seq(&frame), last + 1);
                        last = seq(&frame);
                    }
                }
            }
            Some(Ok(Message::Close(Some(frame)))) => {
                assert_eq!(u16::from(frame.code), 4001);
                break;
            }
            Some(Ok(_)) => {}
            other => panic!("close 프레임이 와야 한다: {other:?}"),
        }
    }
}

#[tokio::test]
async fn a_replaced_client_resumes_from_its_last_seq_on_the_new_connection() {
    let mut server = Server::start().await;
    let mut first = server.connect("/worlds/dev/ws?resume_from=0").await;
    server.step().await;
    server.step().await;
    assert_eq!(seq(&recv(&mut first).await), 1);
    assert_eq!(seq(&recv(&mut first).await), 2);
    server.step().await;
    // 다른 기기에서 마지막으로 본 seq 2 부터 이어 붙는다 (`after_seq` 는 `resume_from` 의 별칭).
    let mut second = server.connect("/worlds/dev/ws?after_seq=2").await;
    assert_eq!(seq(&recv(&mut second).await), 3);
    server.step().await;
    assert_eq!(seq(&recv(&mut second).await), 4);
}

#[tokio::test]
async fn battle_messages_share_the_socket_without_seq_or_state_version() {
    let server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws?resume_from=0").await;
    // 구독이 자리 잡을 때까지 이벤트 하나로 동기화한다.
    let mut server = server;
    server.step().await;
    assert_eq!(seq(&recv(&mut client).await), 1);

    let frame = BattleFrame {
        battle_id: BattleId(7),
        tick: 3,
        units: Vec::new(),
        events: Vec::new(),
        available_actions: Vec::new(),
    };
    server
        .state
        .publish_battle("dev", BattleMessage::BattleFrame(frame))
        .unwrap();
    let message = recv(&mut client).await;
    assert_eq!(message["kind"], "battle_frame");
    assert_eq!(message["tick"], 3);
    assert!(message.get("seq").is_none());
    assert!(message.get("state_version").is_none());
}

#[tokio::test]
async fn unknown_world_is_not_upgraded() {
    let server = Server::start().await;
    let result = connect_async(format!("ws://{}/worlds/nope/ws", server.addr)).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn shutdown_closes_connections_with_going_away() {
    let server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws?resume_from=0").await;
    server.state.begin_shutdown();
    loop {
        match timeout(WAIT, client.next()).await.unwrap() {
            Some(Ok(Message::Close(Some(frame)))) => {
                assert_eq!(u16::from(frame.code), 1001);
                break;
            }
            Some(Ok(_)) => {}
            other => panic!("close 프레임이 와야 한다: {other:?}"),
        }
    }
}

#[tokio::test]
async fn point_move_events_carry_the_path_and_the_stopped_point() {
    let server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws").await;
    assert_eq!(recv(&mut client).await["kind"], "snapshot");

    let post = |body: Value| {
        let request = Request::post("/worlds/dev/actions")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        server.app.clone().oneshot(request)
    };
    let started = post(
        json!({"action_id": "move_to_point", "target": {"x": 36.0, "y": 70.0},
        "expected_state_version": 1, "idempotency_key": "p1"}),
    )
    .await
    .unwrap();
    assert_eq!(started.status(), StatusCode::OK);
    let event = recv(&mut client).await;
    assert_eq!(event["kind"], "move_started");
    let path = &event["payload"]["path"];
    assert_eq!(path["mode"], "walk");
    assert_eq!(path["points"].as_array().unwrap().len(), 2);
    assert!(event["payload"].get("route").is_none());

    let cancelled = post(json!({"action_id": "cancel_move",
        "expected_state_version": 2, "idempotency_key": "p2"}))
    .await
    .unwrap();
    assert_eq!(cancelled.status(), StatusCode::OK);
    let event = recv(&mut client).await;
    assert_eq!(event["kind"], "move_cancelled");
    assert!(event["payload"]["point"]["x"].is_number());
    assert!(event["payload"].get("position").is_none());
}

#[tokio::test]
async fn nearby_updates_share_the_socket_without_seq_or_state_version() {
    let mut server = Server::start().await;
    let mut client = server.connect("/worlds/dev/ws?resume_from=0").await;
    // 재전송으로 시작하면 현재 주변 목록이 먼저 온다.
    assert_eq!(recv_any(&mut client).await["kind"], "nearby_updated");
    server.step().await; // 이동 시작: 이벤트 하나와 주변 갱신 하나
    let mut kinds = Vec::new();
    let mut nearby = Value::Null;
    for _ in 0..2 {
        let frame = recv_any(&mut client).await;
        kinds.push(frame["kind"].as_str().unwrap().to_owned());
        if frame["kind"] == "nearby_updated" {
            nearby = frame;
        }
    }
    kinds.sort();
    assert_eq!(kinds, ["move_started", "nearby_updated"]);
    assert!(nearby.get("seq").is_none());
    assert!(nearby.get("state_version").is_none());
    assert!(nearby["payload"]["radius_km"].is_number());
    assert!(nearby["payload"]["entries"].is_array());
}

#[tokio::test]
async fn a_resuming_client_gets_the_current_nearby_list_after_the_replay() {
    let mut server = Server::start().await;
    server.step().await;
    let mut client = server.connect("/worlds/dev/ws").await;
    send_resume(&mut client, 0).await;
    assert_eq!(seq(&recv(&mut client).await), 1);
    let frame = recv_any(&mut client).await;
    assert_eq!(frame["kind"], "nearby_updated");
    assert!(frame.get("seq").is_none());
}
