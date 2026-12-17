//! 전투 런타임 WebSocket 통합 테스트: 실제 소켓·실제 시간으로 프레임이 초당 약 5회 오고,
//! 재접속하면 스냅샷 뒤에 전투 스냅샷이 먼저 온다.
#![allow(clippy::unwrap_used)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::time::GameTime;
use living_world_domain::unit::Tactic;
use living_world_rules::battle::{BattleId, BattleParticipant, BattleSetup, Bounty, Side};
use serde_json::Value;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use world_engine::AppState;
use world_engine::battle::StartBattle;
use world_engine::clock::FrozenClock;

const WAIT: Duration = Duration::from_secs(5);

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn participant(id: u64, side: Side, player: bool, hp: u32) -> BattleParticipant {
    let stats = Attributes {
        max_hp: hp,
        max_mp: 30,
        attack: 3,
        defense: 2,
        accuracy: 10,
        evasion: 0,
    };
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats,
        hp,
        mp: 30,
        tactic: Tactic::default(),
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

fn setup() -> BattleSetup {
    BattleSetup::new(
        BattleId(7),
        1,
        vec![
            participant(1, Side::Allied, true, 400),
            participant(2, Side::Hostile, false, 900),
        ],
    )
}

async fn server() -> (AppState, SocketAddr) {
    let state = AppState::dev(Arc::new(FrozenClock::new(GameTime(63_189_600)))).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, world_engine::router(state.clone())).into_future());
    (state, addr)
}

async fn connect(addr: SocketAddr) -> Client {
    connect_async(format!("ws://{addr}/worlds/dev/ws"))
        .await
        .unwrap()
        .0
}

async fn recv(client: &mut Client) -> Value {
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

/// 다음 `kind` 가 `want` 인 전투 메시지.
async fn recv_kind(client: &mut Client, want: &str) -> Value {
    loop {
        let message = recv(client).await;
        if message["kind"] == want {
            return message;
        }
    }
}

#[tokio::test]
async fn frames_arrive_about_five_times_a_second_without_seq() {
    let (state, addr) = server().await;
    let mut client = connect(addr).await;
    let snapshot = recv(&mut client).await;
    assert_eq!(snapshot["kind"], "snapshot");
    state
        .start_battle("dev", StartBattle::new(setup()))
        .await
        .unwrap();
    let started = Instant::now();
    let mut ticks = Vec::new();
    while ticks.len() < 6 {
        let frame = recv_kind(&mut client, "battle_frame").await;
        assert!(frame.get("seq").is_none() && frame.get("state_version").is_none());
        assert!(frame["available_actions"].is_array());
        ticks.push(frame["tick"].as_u64().unwrap());
    }
    assert_eq!(ticks, vec![1, 2, 3, 4, 5, 6]);
    // 6틱 = 1.2 초(가설 5Hz). 여유를 두고 확인한다.
    let elapsed = started.elapsed();
    assert!(elapsed > Duration::from_millis(900) && elapsed < Duration::from_millis(2_000));
}

#[tokio::test]
async fn a_reconnect_mid_battle_receives_the_battle_snapshot_first() {
    let (state, addr) = server().await;
    state
        .start_battle("dev", StartBattle::new(setup()))
        .await
        .unwrap();
    sleep(Duration::from_millis(700)).await;
    let mut client = connect(addr).await;
    let world = recv(&mut client).await;
    assert_eq!(world["kind"], "snapshot");
    let battle = recv(&mut client).await;
    assert_eq!(battle["kind"], "battle_snapshot");
    assert!(battle["frame"]["tick"].as_u64().unwrap() >= 3);
    assert_eq!(battle["start"]["battle_id"], 7);
    assert!(battle.get("seq").is_none());
}
