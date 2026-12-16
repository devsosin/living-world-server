//! 시작·틱·종료와 월드 시계·이벤트의 관계.

use living_world_protocol::{BattleEndInfo, BattleResult, EventBody, EventSeq};

use super::fixture::{TICK, rig, setup};
use crate::battle::StartBattle;
use crate::clock::Clock;
use crate::world::DEV_WORLD_ID;

#[tokio::test(start_paused = true)]
async fn frames_follow_the_tick_period_with_available_actions() {
    let mut rig = rig();
    let info = rig.start(1).await;
    assert_eq!(u64::from(info.tick_ms), TICK.as_millis() as u64);
    rig.ticks(5).await;
    let frames = rig.drain();
    let ticks: Vec<u32> = frames.iter().map(|f| f.tick).collect();
    assert_eq!(ticks, vec![1, 2, 3, 4, 5]);
    assert!(frames.iter().all(|f| !f.available_actions.is_empty()));
}

#[tokio::test(start_paused = true)]
async fn start_and_end_consume_a_seq_but_frames_do_not() {
    let rig = rig();
    let before = rig.world(|s| (s.events.last_seq(), s.state_version)).await;
    rig.start(1).await;
    let started = rig.world(|s| (s.events.last_seq(), s.state_version)).await;
    assert_eq!(started.0, EventSeq(before.0.0 + 1));
    assert_eq!(started.1.0, before.1.0 + 1);
    rig.ticks(10).await;
    assert_eq!(rig.world(|s| s.events.last_seq()).await, started.0);
    rig.ticks(150).await;
    let ended = rig.world(|s| (s.events.last_seq(), s.state_version)).await;
    assert_eq!(ended.0, EventSeq(started.0.0 + 1));
    assert_eq!(ended.1.0, started.1.0 + 1);
}

#[tokio::test(start_paused = true)]
async fn the_world_game_time_is_the_same_before_and_after_a_battle() {
    let rig = rig();
    rig.time.advance_seconds(100);
    let before = rig.clock.now().game_time;
    rig.start(1).await;
    // 전투 중에 실제 시간이 흘러도 월드 게임 시각은 서지 않고 움직이지 않는다.
    rig.time.advance_seconds(30);
    rig.ticks(40).await;
    assert_eq!(rig.clock.now().game_time, before);
    rig.ticks(150).await;
    assert!(rig.world(|s| s.battle).await.is_none());
    assert_eq!(rig.clock.now().game_time, before);
    // 끝난 뒤에는 다시 흐른다.
    rig.time.advance_seconds(10);
    assert!(rig.clock.now().game_time > before);
}

#[tokio::test(start_paused = true)]
async fn a_battle_ends_by_itself_without_any_connection() {
    let rig = rig();
    let captured = rig.start_capturing(1).await;
    assert!(rig.world(|s| s.battle).await.is_some());
    // 구독자 없이 틱 상한(150)을 지난다.
    rig.ticks(160).await;
    assert!(rig.world(|s| s.battle).await.is_none());
    let report = captured.lock().unwrap().clone().unwrap();
    assert!(report.end.tick <= 150);
    assert!(matches!(
        report.end.result,
        BattleResult::Draw | BattleResult::Victory { .. } | BattleResult::Defeat { .. }
    ));
    let events = rig.world(|s| s.events.since(EventSeq(0))).await;
    assert!(matches!(
        events.last().map(|e| &e.body),
        // 월드가 전투 장소(`place`)를 채워 확정한다. 나머지는 보고와 같다.
        Some(EventBody::BattleEnded(end)) if BattleEndInfo { place: None, ..end.clone() } == report.end
    ));
    assert!(rig.app.battles().get(DEV_WORLD_ID).is_none());
}

#[tokio::test(start_paused = true)]
async fn a_second_battle_cannot_start_while_one_runs_and_can_after() {
    let rig = rig();
    rig.start(1).await;
    let again = rig
        .app
        .start_battle(DEV_WORLD_ID, StartBattle::new(setup(2)))
        .await;
    assert!(again.is_err());
    rig.ticks(160).await;
    rig.start(2).await;
    assert!(rig.world(|s| s.battle).await.is_some());
}
