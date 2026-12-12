use living_world_domain::ids::LocationId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, EventBody, EventSeq, IdempotencyKey,
    StateVersion,
};

use super::*;
use crate::world::WorldState;
use crate::world::constants::IDEMPOTENCY_LIMIT;

fn request(key: &str, target: &str) -> ActionRequest {
    ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some(target.into()),
        replace_target_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey(key.into()),
    }
}

fn accepted(job: &str) -> ActionAccepted {
    ActionAccepted {
        action_job_id: ActionJobId(job.into()),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: StateVersion(2),
        available_actions: Vec::new(),
    }
}

#[test]
fn same_key_same_request_replays_first_response() {
    let mut log = IdempotencyLog::new();
    assert_eq!(log.lookup(&request("k", "a")), Lookup::Miss);
    log.record(request("k", "a"), accepted("job_1"));
    assert_eq!(
        log.lookup(&request("k", "a")),
        Lookup::Replay(accepted("job_1"))
    );
}

#[test]
fn same_key_different_request_conflicts() {
    let mut log = IdempotencyLog::new();
    log.record(request("k", "a"), accepted("job_1"));
    assert_eq!(log.lookup(&request("k", "b")), Lookup::Conflict);
}

#[test]
fn oldest_key_is_forgotten_past_the_limit() {
    let mut log = IdempotencyLog::new();
    for n in 0..=IDEMPOTENCY_LIMIT {
        log.record(request(&format!("k{n}"), "a"), accepted("job"));
    }
    assert_eq!(log.lookup(&request("k0", "a")), Lookup::Miss);
    assert!(matches!(log.lookup(&request("k1", "a")), Lookup::Replay(_)));
}

#[test]
fn events_get_increasing_seq_and_reach_subscribers() {
    let mut log = EventLog::new();
    let mut inbox = log.subscribe();
    let body = || EventBody::MoveCompleted {
        location: LocationId::new("gate"),
    };
    log.append(StateVersion(2), "a".into(), body());
    log.append(StateVersion(3), "b".into(), body());
    assert_eq!(log.last_seq(), EventSeq(2));
    assert_eq!(log.since(EventSeq(1)).len(), 1);
    assert_eq!(inbox.try_recv().unwrap().seq, EventSeq(1));
}

#[tokio::test]
async fn actor_runs_jobs_in_order() {
    let store = WorldStore::spawn(builtin_state_for_test());
    let first = store.run(|state| state.last_job += 1).await;
    let second = store.run(|state| state.last_job).await.unwrap();
    assert!(first.is_ok());
    assert_eq!(second, 1);
}

fn builtin_state_for_test() -> WorldState {
    super::initial::builtin_state().unwrap()
}

#[test]
fn jobs_come_out_in_due_order_and_only_when_due() {
    let mut queue = JobQueue::new();
    queue.schedule(GameTime(300), JobKind::MoveArrival);
    queue.schedule(GameTime(100), JobKind::MoveArrival);
    assert_eq!(queue.next_due(), Some(GameTime(100)));
    assert_eq!(queue.pop_due(GameTime(99)), None);
    assert_eq!(queue.pop_due(GameTime(100)), Some(JobKind::MoveArrival));
    assert_eq!(queue.pop_due(GameTime(100)), None);
    assert_eq!(queue.next_due(), Some(GameTime(300)));
}

#[test]
fn cancel_removes_every_job_of_the_kind() {
    let mut queue = JobQueue::new();
    queue.schedule(GameTime(100), JobKind::MoveArrival);
    queue.cancel(JobKind::MoveArrival);
    assert!(queue.is_empty());
    assert_eq!(queue.next_due(), None);
}
