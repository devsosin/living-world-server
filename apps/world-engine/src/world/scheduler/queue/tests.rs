//! 작업 큐: 만기 순서, 같은 시각 타이브레이크, 저장·복원 뒤에도 같은 순서.

use std::iter::from_fn;

use living_world_domain::time::GameTime;

use super::*;

fn job(due: u64, kind: JobKind, seq: u64) -> ScheduledJob {
    ScheduledJob {
        due: GameTime(due),
        kind,
        seq,
        owner: None,
    }
}

#[test]
fn jobs_come_out_in_due_order_and_only_when_due() {
    let mut queue = JobQueue::new();
    queue.schedule(GameTime(300), JobKind::MoveArrival);
    queue.schedule(GameTime(100), JobKind::MoveArrival);
    assert_eq!(queue.next_due(), Some(GameTime(100)));
    assert_eq!(queue.pop_due(GameTime(99)), None);
    assert_eq!(
        queue.pop_due(GameTime(100)),
        Some(job(100, JobKind::MoveArrival, 2))
    );
    assert_eq!(queue.pop_due(GameTime(100)), None);
    assert_eq!(queue.next_due(), Some(GameTime(300)));
}

#[test]
fn same_due_time_runs_in_registration_order() {
    let mut queue = JobQueue::new();
    queue.schedule(GameTime(50), JobKind::WarStage);
    queue.schedule(GameTime(50), JobKind::FactionTick);
    queue.schedule(GameTime(50), JobKind::EventStage);
    let kinds: Vec<JobKind> = from_fn(|| queue.pop_due(GameTime(50)))
        .map(|job| job.kind)
        .collect();
    assert_eq!(
        kinds,
        [JobKind::WarStage, JobKind::FactionTick, JobKind::EventStage]
    );
}

#[test]
fn same_input_gives_same_order_even_after_restore() {
    let build = || {
        let mut queue = JobQueue::new();
        for (due, kind) in [
            (20, JobKind::FactionTick),
            (10, JobKind::EventStage),
            (20, JobKind::WarStage),
            (10, JobKind::NearbyRefresh),
        ] {
            queue.schedule(GameTime(due), kind);
        }
        queue
    };
    let drain = |mut queue: JobQueue| -> Vec<ScheduledJob> {
        from_fn(|| queue.pop_due(GameTime(100))).collect()
    };
    let original = build();
    let restored = JobQueue::restore(original.entries(), original.registered());
    assert_eq!(drain(build()), drain(original));
    let mut after = JobQueue::restore(build().entries(), 4);
    after.schedule(GameTime(10), JobKind::MoveArrival);
    assert_eq!(drain(restored).len(), 4);
    // 복원 뒤에 등록한 작업은 같은 시각의 기존 작업 뒤에 선다.
    let seqs: Vec<u64> = drain(after)
        .iter()
        .filter(|job| job.due == GameTime(10))
        .map(|job| job.seq)
        .collect();
    assert_eq!(seqs, [2, 4, 5]);
}

#[test]
fn every_kind_survives_its_stored_name() {
    for kind in [
        JobKind::MoveArrival,
        JobKind::EncounterCheck,
        JobKind::NearbyRefresh,
        JobKind::FactionTick,
        JobKind::EventStage,
        JobKind::WarStage,
    ] {
        assert_eq!(JobKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(JobKind::parse("nope"), None);
}

#[test]
fn cancel_removes_every_job_of_the_kind() {
    let mut queue = JobQueue::new();
    queue.schedule(GameTime(100), JobKind::MoveArrival);
    queue.schedule(GameTime(100), JobKind::WarStage);
    queue.cancel(JobKind::MoveArrival);
    assert_eq!(queue.len(), 1);
    queue.cancel(JobKind::WarStage);
    assert!(queue.is_empty());
    assert_eq!(queue.next_due(), None);
}

fn personal(queue: &mut JobQueue, owner: u64, due: u64, kind: JobKind) {
    queue.set_focus(owner);
    queue.schedule(GameTime(due), kind);
}

#[test]
fn a_held_characters_jobs_wait_while_the_others_and_the_world_go_on() {
    let mut queue = JobQueue::new();
    personal(&mut queue, 1, 100, JobKind::RestEnd);
    personal(&mut queue, 2, 120, JobKind::RestEnd);
    queue.schedule(GameTime(130), JobKind::FactionTick);
    queue.hold(1, GameTime(50));
    assert_eq!(queue.next_due(), Some(GameTime(120)));
    let owners: Vec<Option<u64>> = from_fn(|| queue.pop_due(GameTime(200)))
        .map(|job| job.owner)
        .collect();
    assert_eq!(owners, vec![Some(2), None]);
    assert_eq!(queue.len(), 1);
    assert_eq!(queue.next_due(), None);
}

#[test]
fn releasing_pushes_the_characters_jobs_back_by_the_time_held() {
    let mut queue = JobQueue::new();
    personal(&mut queue, 1, 100, JobKind::RestEnd);
    personal(&mut queue, 2, 100, JobKind::RestEnd);
    queue.hold(1, GameTime(50));
    queue.release(1, GameTime(80));
    let due: Vec<(Option<u64>, u64)> = queue
        .entries()
        .iter()
        .map(|job| (job.owner, job.due.0))
        .collect();
    assert_eq!(due, vec![(Some(2), 100), (Some(1), 130)]);
    // 풀린 뒤에는 보통 작업처럼 나온다.
    assert_eq!(
        queue.pop_due(GameTime(100)).map(|job| job.owner),
        Some(Some(2))
    );
    assert_eq!(
        queue.pop_due(GameTime(130)).map(|job| job.owner),
        Some(Some(1))
    );
}

#[test]
fn holding_twice_keeps_the_first_moment_and_releasing_an_unheld_character_does_nothing() {
    let mut queue = JobQueue::new();
    personal(&mut queue, 1, 100, JobKind::RestEnd);
    queue.release(1, GameTime(500));
    assert_eq!(queue.next_due(), Some(GameTime(100)));
    queue.hold(1, GameTime(10));
    queue.hold(1, GameTime(40));
    queue.release(1, GameTime(60));
    assert_eq!(queue.next_due(), Some(GameTime(150)));
}
