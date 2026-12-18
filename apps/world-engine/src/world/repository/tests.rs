use living_world_domain::ids::LocationId;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, EventBody, EventSeq, IdempotencyKey,
    StateVersion,
};

use super::*;
use crate::world::WorldState;
use crate::world::constants::{IDEMPOTENCY_LIMIT, REPLAY_LIMIT};

fn request(key: &str, target: &str) -> ActionRequest {
    ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some(target.into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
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
        location: Some(LocationId::new("gate")),
        point: None,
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

fn log_with(count: u64) -> EventLog {
    let mut log = EventLog::new();
    for n in 0..count {
        log.append(
            StateVersion(n + 2),
            "e".into(),
            EventBody::MoveCompleted {
                location: Some(LocationId::new("gate")),
                point: None,
            },
        );
    }
    log
}

#[test]
fn replay_after_returns_the_contiguous_tail() {
    let log = log_with(5);
    let seqs: Vec<u64> = log
        .replay_after(EventSeq(2))
        .unwrap()
        .iter()
        .map(|event| event.seq.0)
        .collect();
    assert_eq!(seqs, [3, 4, 5]);
    assert_eq!(log.replay_after(EventSeq(5)), Some(Vec::new()));
}

#[test]
fn replay_after_gives_up_when_the_client_is_ahead_or_the_gap_is_large() {
    let log = log_with(REPLAY_LIMIT + 3);
    assert_eq!(log.replay_after(EventSeq(REPLAY_LIMIT + 4)), None);
    assert_eq!(log.replay_after(EventSeq(2)), None);
    assert!(log.replay_after(EventSeq(3)).is_some());
}

#[test]
fn npcs_at_lists_the_place_in_id_order_and_is_stable_across_builds() {
    let ids = |state: &WorldState, place: &str| -> Vec<String> {
        state
            .catalog
            .npcs_at(&LocationId::new(place))
            .map(|npc| npc.id.0.clone())
            .collect()
    };
    let first = initial::builtin_state().unwrap();
    let second = initial::builtin_state().unwrap();
    assert_eq!(
        ids(&first, "gate"),
        ["class_instructor", "gate_captain", "gate_innkeeper"]
    );
    assert_eq!(ids(&first, "gate"), ids(&second, "gate"));
    assert_eq!(ids(&first, "merchant_post"), ["merchant_broker"]);
    assert!(ids(&first, "north_forest").is_empty());
}

#[test]
fn appended_events_carry_a_template_staging() {
    let mut log = EventLog::new();
    let event = log.append(
        StateVersion(2),
        "문장".into(),
        EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    );
    let staging = event.staging.clone().unwrap();
    assert_eq!(staging.text, "문장");
    assert_eq!(staging.source, living_world_protocol::LineSource::Template);
}

#[test]
fn restored_events_get_their_template_staging_back() {
    let mut source = EventLog::new();
    let mut stored = source
        .append(
            StateVersion(2),
            "문장".into(),
            EventBody::MoveCompleted {
                location: None,
                point: None,
            },
        )
        .clone();
    stored.staging = None;
    let log = EventLog::restore(vec![stored], EventSeq(1));
    assert_eq!(
        log.since(EventSeq(0))[0].staging.as_ref().unwrap().text,
        "문장"
    );
}

#[test]
fn an_ai_staging_is_kept_on_restore_and_never_replaced_by_the_template() {
    let mut source = EventLog::new();
    let mut stored = source
        .append(
            StateVersion(2),
            "템플릿 문장".into(),
            EventBody::MoveCompleted {
                location: None,
                point: None,
            },
        )
        .clone();
    stored.staging = Some(living_world_protocol::EventStaging {
        text: "AI 서술".into(),
        source: living_world_protocol::LineSource::Ai,
    });
    let log = EventLog::restore(vec![stored], EventSeq(1));
    let staging = log.since(EventSeq(0))[0].staging.clone().unwrap();
    assert_eq!(staging.text, "AI 서술");
    assert_eq!(staging.source, living_world_protocol::LineSource::Ai);
}
