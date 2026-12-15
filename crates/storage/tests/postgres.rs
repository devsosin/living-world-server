//! PostgreSQL 어댑터 통합 시험 (`#[ignore]`: `scripts/verify-db.sh` 가 일회용 DB 로 돌린다).
//! `#[sqlx::test]` 가 시험마다 새 DB 를 만들고 `migrations/` 를 적용한다.

use living_world_protocol::{EventBody, EventSeq, StateVersion, WorldEvent};
use living_world_storage::{
    DocRecord, JobRecord, PersistedWorld, PgStorage, RoamerRecord, StorageError, WorldStorage,
};
use serde_json::json;
use sqlx::PgPool;

fn event(seq: u64) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq + 1),
        text: format!("이벤트 {seq}"),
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
        game_time: 4_000_000,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 1_700_000_000_000,
        state: json!({"character": {"hp": 7}, "rng": 42}),
        jobs: vec![
            JobRecord {
                ordinal: 2,
                due: 300,
                kind: "encounter_check".into(),
            },
            JobRecord {
                ordinal: 1,
                due: 200,
                kind: "move_arrival".into(),
            },
        ],
        roamers: vec![
            RoamerRecord {
                roamer_id: 1,
                respawn_at: None,
            },
            RoamerRecord {
                roamer_id: 2,
                respawn_at: Some(900),
            },
        ],
        factions: vec![DocRecord {
            key: "redfang_orcs".into(),
            tag: String::new(),
            doc: json!({"food": 10, "troops": 4}),
        }],
        territories: vec![DocRecord {
            key: "gray_borderlands".into(),
            tag: String::new(),
            doc: json!({"stability": 45}),
        }],
        incidents: vec![DocRecord {
            key: "evt_1".into(),
            tag: "active".into(),
            doc: json!({"progress": 3}),
        }],
    }
}

fn sorted(mut world: PersistedWorld) -> PersistedWorld {
    world.jobs.sort_by_key(|job| (job.due, job.ordinal));
    world
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn empty_database_has_no_world(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    assert_eq!(storage.load("dev").await.unwrap(), None);
    assert!(storage.recent_events("dev", 10).await.unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn commit_then_load_gives_the_same_world(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .commit("dev", &[event(1), event(2)], &world(2))
        .await
        .unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(world(2))));
    assert_eq!(storage.load("other").await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn later_commit_replaces_snapshot_jobs_and_roamers(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage.commit("dev", &[event(1)], &world(1)).await.unwrap();
    let mut next = world(2);
    next.jobs.truncate(1);
    next.roamers.clear();
    next.factions[0].doc = json!({"food": 99, "troops": 1});
    next.incidents.clear();
    storage.commit("dev", &[event(2)], &next).await.unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(next)));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn events_come_back_in_seq_order_and_resend_is_harmless(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .commit("dev", &[event(1), event(2), event(3)], &world(3))
        .await
        .unwrap();
    // 재시도: 같은 이벤트를 다시 보내도 중복이 생기지 않는다.
    storage
        .commit("dev", &[event(3), event(4)], &world(4))
        .await
        .unwrap();
    let after = storage.events_after("dev", EventSeq(1), 10).await.unwrap();
    assert_eq!(after, vec![event(2), event(3), event(4)]);
    let recent = storage.recent_events("dev", 2).await.unwrap();
    assert_eq!(recent, vec![event(3), event(4)]);
    assert!(
        storage
            .events_after("dev", EventSeq(4), 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn event_log_is_append_only(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    storage.commit("dev", &[event(1)], &world(1)).await.unwrap();
    let update = sqlx::query("UPDATE world_events SET text = 'x'")
        .execute(&pool)
        .await;
    let delete = sqlx::query("DELETE FROM world_events").execute(&pool).await;
    assert!(update.is_err() && delete.is_err());
    assert_eq!(
        storage.recent_events("dev", 5).await.unwrap(),
        vec![event(1)]
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn failed_commit_writes_nothing(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let mut broken = world(1);
    // bigint 를 넘는 값: 이벤트를 쓴 뒤 저장본 단계에서 실패한다.
    broken.game_time = u64::MAX;
    let result = storage.commit("dev", &[event(1)], &broken).await;
    assert!(matches!(result, Err(StorageError::Corrupt(_))));
    assert!(storage.recent_events("dev", 5).await.unwrap().is_empty());
    assert_eq!(storage.load("dev").await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn migrate_is_repeatable(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage.migrate().await.unwrap();
    storage.migrate().await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn catalog_schema_exists_with_empty_tables_and_meta_row(pool: PgPool) {
    for table in [
        "species",
        "items",
        "skills",
        "unit_skills",
        "classes",
        "variant_titles",
        "variant_traits",
        "dungeons",
        "drop_tables",
        "shops",
        "changes",
    ] {
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM catalog.{table}"
        )))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    let version: i32 = sqlx::query_scalar("SELECT catalog_version FROM catalog.meta")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(version, 0);
}
