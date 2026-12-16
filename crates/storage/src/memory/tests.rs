mod commands;

use living_world_domain::world::seed_rows;
use living_world_protocol::{EventBody, StateVersion};
use serde_json::json;

use super::*;
use crate::model::{DocRecord, JobRecord, RoamerRecord};
use crate::port::CatalogStore;

fn event(seq: u64) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq + 1),
        text: format!("이벤트 {seq}"),
        narration: None,
        body: EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    }
}

fn world(last_seq: u64) -> PersistedWorld {
    PersistedWorld {
        last_seq,
        state_version: last_seq + 1,
        game_time: 100,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 5,
        state: json!({"k": 1}),
        jobs: vec![JobRecord {
            ordinal: 1,
            due: 200,
            kind: "move_arrival".into(),
        }],
        roamers: vec![RoamerRecord {
            roamer_id: 3,
            respawn_at: Some(900),
        }],
        factions: vec![DocRecord {
            key: "redfang_orcs".into(),
            tag: String::new(),
            doc: json!({"food": 10}),
        }],
        territories: Vec::new(),
        incidents: Vec::new(),
    }
}

#[tokio::test]
async fn empty_world_loads_none() {
    assert_eq!(MemoryStorage::new().load("w").await.unwrap(), None);
}

#[tokio::test]
async fn commit_then_load_round_trips() {
    let storage = MemoryStorage::new();
    storage
        .commit("w", &[event(1), event(2)], &world(2))
        .await
        .unwrap();
    assert_eq!(storage.load("w").await.unwrap(), Some(world(2)));
    assert_eq!(storage.load("other").await.unwrap(), None);
}

#[tokio::test]
async fn events_page_by_seq_and_ignore_duplicates() {
    let storage = MemoryStorage::new();
    storage
        .commit("w", &[event(1), event(2), event(3)], &world(3))
        .await
        .unwrap();
    storage
        .commit("w", &[event(3), event(4)], &world(4))
        .await
        .unwrap();
    let after = storage.events_after("w", EventSeq(1), 2).await.unwrap();
    assert_eq!(after.iter().map(|e| e.seq.0).collect::<Vec<_>>(), [2, 3]);
    let recent = storage.recent_events("w", 3).await.unwrap();
    assert_eq!(
        recent.iter().map(|e| e.seq.0).collect::<Vec<_>>(),
        [2, 3, 4]
    );
}

#[tokio::test]
async fn memory_catalog_applies_idempotently() {
    let storage = MemoryStorage::new();
    let mut seed = seed_rows().unwrap();
    let first = storage.apply_catalog(&seed, None).await.unwrap();
    assert_eq!(first.catalog_version, 1);
    assert!(
        storage
            .apply_catalog(&seed, None)
            .await
            .unwrap()
            .changes
            .is_empty()
    );
    seed.get_mut("shops").unwrap().remove(0);
    let next = storage.apply_catalog(&seed, None).await.unwrap();
    assert_eq!((next.catalog_version, next.changes.len()), (2, 1));
}
