//! 이동 완료 작업: 수동 시계로 시간을 옮기며 확인한다 (실제 대기 없음).

use std::sync::Arc;

use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, IdempotencyKey, StateVersion,
};

use crate::clock::{ManualTime, ScaledClock};
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::usecase::{act, settle, snapshot};

const START: u64 = 63_189_600;

struct Fixture {
    store: WorldStore,
    clock: Arc<ScaledClock>,
    time: Arc<ManualTime>,
}

impl Fixture {
    async fn act(&self, request: ActionRequest) -> Result<(), WorldError> {
        act(&self.store, self.clock.clone(), request)
            .await
            .map(drop)
    }

    async fn settle(&self) {
        settle(&self.store, self.clock.clone()).await.unwrap();
    }

    async fn position(&self) -> Position {
        self.store
            .run(|state| state.character.position.clone())
            .await
            .unwrap()
    }

    async fn version(&self) -> StateVersion {
        self.store.run(|state| state.state_version).await.unwrap()
    }

    async fn kinds(&self) -> Vec<&'static str> {
        let events = self
            .store
            .run(|state| state.events.since(EventSeq(0)))
            .await
            .unwrap();
        events
            .iter()
            .map(|event| match event.body {
                EventBody::MoveStarted { .. } => "started",
                EventBody::MoveCompleted { .. } => "completed",
                EventBody::MoveCancelled { .. } => "cancelled",
                EventBody::EncounterStarted { .. } => "encounter",
                _ => "other",
            })
            .collect()
    }

    /// 도착지 위험도를 최대로(조우 확정) 또는 조우 테이블을 없앤다.
    async fn set_encounter(&self, certain: bool) {
        self.store
            .run(move |state| {
                let id = LocationId::new("north_forest");
                let location = state.map.locations.iter_mut().find(|l| l.id == id).unwrap();
                if certain {
                    location.danger = 10;
                } else {
                    location.encounter_table = None;
                }
            })
            .await
            .unwrap();
    }
}

fn request(action: ActionId, target: Option<&str>, version: u64, key: &str) -> ActionRequest {
    ActionRequest {
        action_id: action,
        target_id: target.map(Into::into),
        replace_target_id: None,
        expected_state_version: StateVersion(version),
        idempotency_key: IdempotencyKey(key.into()),
    }
}

fn fixture() -> Fixture {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    Fixture {
        store: WorldStore::spawn(builtin_state().unwrap()),
        clock,
        time,
    }
}

fn go(target: &str, version: u64, key: &str) -> ActionRequest {
    request(ActionId::MoveToLocation, Some(target), version, key)
}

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
    let mid = snapshot(&f.store, f.clock.clone()).await.unwrap();
    let movement = mid.movement.unwrap();
    assert_eq!(movement.progress, 0.5);
    assert_eq!(mid.clock.game_time_seconds, GameTime(START + 900));
    f.time.advance_seconds(150);
    let done = snapshot(&f.store, f.clock.clone()).await.unwrap();
    assert!(done.movement.is_none());
    assert_eq!(done.state_version, StateVersion(3));
}

#[tokio::test]
async fn cancel_stops_on_route_and_drops_the_arrival_job() {
    let f = fixture();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(100);
    f.act(request(ActionId::CancelMove, None, 2, "b"))
        .await
        .unwrap();
    assert_eq!(f.store.run(|state| state.jobs.len()).await.unwrap(), 0);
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
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(f.store.run(|state| state.jobs.len()).await.unwrap(), 1);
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
    let snap = snapshot(&f.store, f.clock.clone()).await.unwrap();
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
    let snap = snapshot(&f.store, f.clock.clone()).await.unwrap();
    assert!(snap.encounter.is_none());
}

#[tokio::test]
async fn paused_world_clock_does_not_complete_moves() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.clock.pause();
    f.time.advance_seconds(10_000);
    f.settle().await;
    assert!(matches!(f.position().await, Position::OnRoute { .. }));
    f.clock.resume();
    f.time.advance_seconds(300);
    f.settle().await;
    assert_eq!(f.version().await, StateVersion(3));
}
