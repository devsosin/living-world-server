//! 주변(`nearby`): 스냅샷과 비버전 갱신이 같은 목록을 주고, 게임 10분당 1회로 묶이는지 확인한다.

use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, EventSeq, NearbyMessage, NearbyView, Snapshot};
use tokio::sync::broadcast::Receiver;

use super::fixture::{Fixture, START, fixture, go};
use crate::clock::{ManualTime, ScaledClock};
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::usecase::snapshot;

async fn listen(f: &Fixture) -> Receiver<NearbyMessage> {
    f.store.run(|state| state.nearby.subscribe()).await.unwrap()
}

fn drain(rx: &mut Receiver<NearbyMessage>) -> Vec<NearbyView> {
    let mut views = Vec::new();
    while let Ok(NearbyMessage::NearbyUpdated(view)) = rx.try_recv() {
        views.push(view);
    }
    views
}

async fn snap(f: &Fixture) -> Snapshot {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
}

/// 위험도 0 의 긴 이동(100 분)이라 조우 없이 판정만 지나간다.
async fn start_long_walk(f: &Fixture) {
    f.set_route(0, 100).await;
    f.act(go("north_forest", 1, "walk")).await.unwrap();
}

#[tokio::test]
async fn the_snapshot_carries_the_list_for_the_moment_it_is_read() {
    let f = fixture();
    let nearby = snap(&f).await.nearby.expect("nearby");
    assert_eq!(nearby.as_of_seconds, GameTime(START));
    assert!(nearby.radius_km > 0.0);
    // 같은 상태·같은 시각이면 두 번 읽어도 같다.
    assert_eq!(snap(&f).await.nearby, Some(nearby));
}

#[tokio::test]
async fn the_same_seed_and_time_give_the_same_list() {
    let (a, b) = (fixture(), fixture());
    a.time.advance_seconds(900);
    b.time.advance_seconds(900);
    assert_eq!(snap(&a).await.nearby, snap(&b).await.nearby);
}

#[tokio::test]
async fn starting_a_move_publishes_once_with_the_snapshot_content() {
    let f = fixture();
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    let sent = drain(&mut rx);
    assert_eq!(sent.len(), 1);
    assert_eq!(snap(&f).await.nearby, Some(sent[0].clone()));
}

#[tokio::test]
async fn publishing_changes_neither_version_nor_the_state_log() {
    let f = fixture();
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    let before = f
        .store
        .run(|s| {
            (
                s.state_version,
                s.events
                    .since(EventSeq(0))
                    .iter()
                    .filter(|e| !matches!(e.body, EventBody::Narration(_)))
                    .count(),
            )
        })
        .await
        .unwrap();
    f.time.advance_seconds(100); // 게임 10분: 판정 1회 → 주기 갱신
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 2);
    let after = f
        .store
        .run(|s| {
            (
                s.state_version,
                s.events
                    .since(EventSeq(0))
                    .iter()
                    .filter(|e| !matches!(e.body, EventBody::Narration(_)))
                    .count(),
            )
        })
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
async fn at_most_one_update_per_ten_game_minutes() {
    let f = fixture();
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    f.time.advance_seconds(50); // 게임 5분: 만기 작업 없음
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 1, "시작 때의 1회뿐");
    f.time.advance_seconds(50);
    f.settle().await;
    f.time.advance_seconds(100);
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 2, "10분·20분 판정마다 1회");
}

#[tokio::test]
async fn catching_up_many_checks_sends_only_the_latest_list() {
    let f = fixture();
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    drain(&mut rx);
    f.time.advance_seconds(900); // 게임 90분이 한꺼번에 밀렸다: 판정 9회
    f.settle().await;
    let sent = drain(&mut rx);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].as_of_seconds, GameTime(START + 90 * 60));
}

#[tokio::test]
async fn arrival_and_cancel_publish_immediately() {
    let f = fixture();
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    f.time.advance_seconds(30);
    f.act(super::fixture::request(
        living_world_protocol::ActionId::CancelMove,
        None,
        2,
        "stop",
    ))
    .await
    .unwrap();
    assert_eq!(
        drain(&mut rx).len(),
        2,
        "출발 1회 + 정지 1회 (10분 안이어도)"
    );
}

#[tokio::test]
async fn sixty_times_speed_still_counts_ten_game_minutes() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 60.0));
    let f = Fixture {
        store: WorldStore::spawn(builtin_state().unwrap()),
        clock,
        time,
    };
    let mut rx = listen(&f).await;
    start_long_walk(&f).await;
    drain(&mut rx);
    f.time.advance_seconds(10); // 60배속: 실제 10초 = 게임 10분
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 1);
    f.time.advance_seconds(4);
    f.settle().await;
    assert!(drain(&mut rx).is_empty());
}

#[tokio::test]
async fn nothing_is_listed_during_a_battle() {
    let f = fixture();
    let mut rx = listen(&f).await;
    f.store.run(|state| state.engaging = true).await.unwrap();
    assert!(snap(&f).await.nearby.is_none());
    f.store
        .run(|state| state.nearby.request(true))
        .await
        .unwrap();
    f.settle().await;
    assert!(drain(&mut rx).is_empty());
}

#[tokio::test]
async fn the_wire_shape_has_no_coordinates() {
    let f = fixture();
    f.time.advance_seconds(3_000);
    let json = serde_json::to_string(&snap(&f).await.nearby).unwrap();
    for key in ["\"x\"", "\"y\"", "\"point\"", "\"position\""] {
        assert!(!json.contains(key), "{key} in {json}");
    }
}

#[tokio::test]
async fn a_stopped_character_is_refreshed_every_ten_game_minutes() {
    let f = fixture();
    let mut rx = listen(&f).await;
    f.settle().await; // 기준 시각을 잡을 뿐 보내지 않는다 (접속 때 스냅샷이 첫 목록이다)
    assert!(drain(&mut rx).is_empty());
    f.time.advance_seconds(50); // 게임 5분
    f.settle().await;
    assert!(drain(&mut rx).is_empty());
    f.time.advance_seconds(50); // 게임 10분
    f.settle().await;
    let sent = drain(&mut rx);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].as_of_seconds, GameTime(START + 600));
    assert_eq!(snap(&f).await.nearby, Some(sent[0].clone()));
    f.time.advance_seconds(100);
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 1);
}

#[tokio::test]
async fn the_refresh_changes_neither_version_nor_the_state_log() {
    let f = fixture();
    f.settle().await;
    let before = f
        .store
        .run(|s| (s.state_version, s.events.since(EventSeq(0)).len()))
        .await
        .unwrap();
    f.time.advance_seconds(1_000);
    f.settle().await;
    let after = f
        .store
        .run(|s| (s.state_version, s.events.since(EventSeq(0)).len()))
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
async fn an_immediate_update_keeps_the_next_refresh_ten_minutes_away() {
    let f = fixture();
    let mut rx = listen(&f).await;
    f.settle().await;
    f.time.advance_seconds(95); // 게임 9분 30초: 아직 주기 전
    f.store
        .run(|state| state.nearby.request(true))
        .await
        .unwrap();
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 1);
    f.time.advance_seconds(50); // 직전 발행 뒤 5분: 주기 갱신은 아직 나가지 않는다
    f.settle().await;
    assert!(drain(&mut rx).is_empty());
    f.time.advance_seconds(50);
    f.settle().await;
    assert_eq!(drain(&mut rx).len(), 1);
}

#[tokio::test]
async fn a_long_stop_catches_up_with_one_update() {
    let f = fixture();
    let mut rx = listen(&f).await;
    f.settle().await;
    f.time.advance_seconds(6_000); // 게임 10시간이 한꺼번에 밀렸다
    f.settle().await;
    let sent = drain(&mut rx);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].as_of_seconds, GameTime(START + 36_000));
}
