//! 명령 큐 규칙: PostgreSQL 구현(`tests/postgres.rs`)이 같은 시나리오를 돌린다.

use serde_json::json;

use crate::commands::{CommandState, MAX_ATTEMPTS, NewCommand, Submitted};
use crate::memory::MemoryStorage;
use crate::port::CommandQueue;

fn command(key: &str) -> NewCommand {
    NewCommand {
        world_id: "dev".into(),
        kind: "settle_due".into(),
        payload: json!({}),
        idempotency_key: key.into(),
    }
}

#[tokio::test]
async fn same_idempotency_key_queues_once() {
    let queue = MemoryStorage::new();
    let first = queue.submit(command("t1"), 0).await.unwrap();
    let second = queue.submit(command("t1"), 5).await.unwrap();
    assert!(matches!(first, Submitted::Queued(_)));
    assert!(matches!(second, Submitted::Duplicate(_)));
    let id = queue.claim("dev", "a", 1000, 10).await.unwrap().unwrap().id;
    assert!(queue.claim("dev", "b", 1000, 10).await.unwrap().is_none());
    assert!(queue.complete(id, "a", false, json!({}), 20).await.unwrap());
}

#[tokio::test]
async fn a_command_commits_once_even_with_two_consumers() {
    let queue = MemoryStorage::new();
    queue.submit(command("t1"), 0).await.unwrap();
    let mine = queue.claim("dev", "a", 1000, 1).await.unwrap().unwrap();
    assert!(queue.claim("dev", "b", 1000, 2).await.unwrap().is_none());
    assert!(
        !queue
            .complete(mine.id, "b", false, json!({}), 3)
            .await
            .unwrap()
    );
    assert!(
        queue
            .complete(mine.id, "a", false, json!({}), 3)
            .await
            .unwrap()
    );
    assert!(
        !queue
            .complete(mine.id, "a", false, json!({}), 4)
            .await
            .unwrap()
    );
    assert_eq!(
        queue.state(mine.id).await.unwrap(),
        Some(CommandState::Done)
    );
}

#[tokio::test]
async fn expired_lease_is_taken_over_and_the_old_owner_loses_it() {
    let queue = MemoryStorage::new();
    queue.submit(command("t1"), 0).await.unwrap();
    let first = queue.claim("dev", "a", 100, 0).await.unwrap().unwrap();
    assert!(queue.claim("dev", "b", 100, 99).await.unwrap().is_none());
    let taken = queue.claim("dev", "b", 100, 100).await.unwrap().unwrap();
    assert_eq!((taken.id, taken.attempts), (first.id, 2));
    assert!(!queue.heartbeat(first.id, "a", 100, 101).await.unwrap());
    assert!(
        !queue
            .complete(first.id, "a", false, json!({}), 102)
            .await
            .unwrap()
    );
    assert!(
        queue
            .complete(taken.id, "b", false, json!({}), 103)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn heartbeat_extends_the_lease() {
    let queue = MemoryStorage::new();
    queue.submit(command("t1"), 0).await.unwrap();
    let claimed = queue.claim("dev", "a", 100, 0).await.unwrap().unwrap();
    assert!(queue.heartbeat(claimed.id, "a", 100, 90).await.unwrap());
    assert!(queue.claim("dev", "b", 100, 150).await.unwrap().is_none());
}

#[tokio::test]
async fn commands_that_keep_failing_end_as_failed() {
    let queue = MemoryStorage::new();
    let Submitted::Queued(id) = queue.submit(command("t1"), 0).await.unwrap() else {
        panic!("새 명령이어야 한다");
    };
    for round in 0..MAX_ATTEMPTS {
        let now = u64::from(round) * 1000;
        assert!(queue.claim("dev", "a", 10, now).await.unwrap().is_some());
    }
    assert!(
        queue
            .claim("dev", "a", 10, 100_000)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(queue.state(id).await.unwrap(), Some(CommandState::Failed));
}

#[tokio::test]
async fn other_worlds_are_not_claimed_and_purge_removes_only_old_finished_rows() {
    let queue = MemoryStorage::new();
    queue.submit(command("t1"), 0).await.unwrap();
    assert!(queue.claim("other", "a", 10, 0).await.unwrap().is_none());
    let claimed = queue.claim("dev", "a", 10, 0).await.unwrap().unwrap();
    queue
        .complete(claimed.id, "a", false, json!({}), 50)
        .await
        .unwrap();
    queue.submit(command("t2"), 0).await.unwrap();
    assert_eq!(queue.purge_finished(50).await.unwrap(), 0);
    assert_eq!(queue.purge_finished(51).await.unwrap(), 1);
    assert_eq!(queue.state(claimed.id).await.unwrap(), None);
    // 지워진 키는 다시 쓸 수 있다.
    assert!(matches!(
        queue.submit(command("t1"), 60).await.unwrap(),
        Submitted::Queued(_)
    ));
}
