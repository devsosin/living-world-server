//! 이동 중 조우·도착 시험: 수동 시계로 시간을 옮기며 확인한다 (실제 대기 없음).

use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, ErrorCode, StateVersion};

use super::fixture::{START, fixture, go, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

#[tokio::test]
async fn position_is_unchanged_before_arrival_and_confirmed_after() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(299);
    f.settle().await;
    assert!(matches!(f.position().await, Position::OnRoute { .. }));
    assert_eq!(f.version().await, StateVersion(2));
    f.time.advance_seconds(1);
    f.settle().await;
    assert_eq!(
        f.position().await,
        Position::AtNode {
            location: LocationId::new("north_forest")
        }
    );
    assert_eq!(f.version().await, StateVersion(3));
    assert_eq!(f.kinds().await, ["started", "completed"]);
}

#[tokio::test]
async fn arrival_is_confirmed_once_even_if_settled_repeatedly() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(600);
    f.settle().await;
    f.settle().await;
    assert_eq!(f.version().await, StateVersion(3));
    assert_eq!(f.kinds().await, ["started", "completed"]);
}

#[tokio::test]
async fn snapshot_settles_due_jobs_and_shows_progress() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(150);
    let mid = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let movement = mid.movement.unwrap();
    assert_eq!(movement.progress, 0.5);
    assert_eq!(mid.clock.game_time_seconds, GameTime(START + 900));
    f.time.advance_seconds(150);
    let done = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(done.movement.is_none());
    assert_eq!(done.state_version, StateVersion(3));
}

#[tokio::test]
async fn cancel_stops_on_route_and_drops_the_arrival_job() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(100);
    f.act(request(ActionId::CancelMove, None, 2, "b"))
        .await
        .unwrap();
    assert_eq!(f.store.run(|state| state.jobs.len() - 4).await.unwrap(), 0);
    f.time.advance_seconds(1_000);
    f.settle().await;
    assert!(matches!(
        f.position().await,
        Position::StoppedOnRoute {
            traveled_seconds: 600,
            ..
        }
    ));
    assert_eq!(f.kinds().await, ["started", "cancelled"]);
}

#[tokio::test]
async fn cancel_after_arrival_is_rejected_as_not_moving() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(400);
    let error = f
        .act(request(ActionId::CancelMove, None, 3, "b"))
        .await
        .unwrap_err();
    let WorldError::Rejected(rejected) = error else {
        panic!("거절이어야 한다");
    };
    assert_eq!(rejected.code, ErrorCode::NotMoving);
}

#[tokio::test]
async fn replayed_key_does_not_create_a_second_job() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(f.store.run(|state| state.jobs.len() - 4).await.unwrap(), 2);
    f.time.advance_seconds(300);
    f.settle().await;
    assert_eq!(f.version().await, StateVersion(3));
}

#[tokio::test]
async fn arrival_with_certain_encounter_emits_encounter_event() {
    let f = fixture();
    f.set_encounter(true).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(f.kinds().await, ["started", "completed", "encounter"]);
    let encounter = snap.encounter.unwrap();
    assert!(["wolf", "forest_boar"].contains(&encounter.species.0.as_str()));
    assert_eq!(snap.state_version, StateVersion(3));
}

#[tokio::test]
async fn next_move_clears_the_encounter() {
    let f = fixture();
    f.set_encounter(true).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    f.act(go("gate", 3, "b")).await.unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.encounter.is_none());
}

#[tokio::test]
async fn a_character_in_battle_does_not_complete_moves_until_released() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    let me = f.hold_time().await;
    f.time.advance_seconds(10_000);
    f.settle().await;
    assert!(matches!(f.position().await, Position::OnRoute { .. }));
    // 풀리면 멈춘 만큼 도착이 뒤로 밀린다: 풀린 직후에는 끝나지 않고 남은 시간이 지나야 끝난다.
    f.release_time(me).await;
    f.settle().await;
    assert!(matches!(f.position().await, Position::OnRoute { .. }));
    f.time.advance_seconds(300);
    f.settle().await;
    assert!(!matches!(f.position().await, Position::OnRoute { .. }));
}
