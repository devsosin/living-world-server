use std::time::Duration;

use living_world_storage::{CommandQueue, MemoryStorage};

use super::*;

fn config() -> Config {
    Config {
        database_url: "unused".into(),
        world_id: "dev".into(),
        tick: Duration::from_millis(1000),
    }
}

#[tokio::test]
async fn one_command_per_interval_even_with_two_workers() {
    let queue = MemoryStorage::new();
    let first = submit_tick(&queue, &config(), 5_100).await.unwrap();
    let second = submit_tick(&queue, &config(), 5_900).await.unwrap();
    assert!(matches!(first, Submitted::Queued(_)));
    assert!(matches!(second, Submitted::Duplicate(_)));
    let next = submit_tick(&queue, &config(), 6_000).await.unwrap();
    assert!(matches!(next, Submitted::Queued(_)));
}

#[tokio::test]
async fn the_command_is_a_settle_due_for_the_configured_world() {
    let queue = MemoryStorage::new();
    submit_tick(&queue, &config(), 0).await.unwrap();
    let claimed = queue.claim("dev", "engine", 100, 0).await.unwrap().unwrap();
    assert_eq!(claimed.kind, "settle_due");
    assert!(
        queue
            .claim("other", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}
