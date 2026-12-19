//! PostgreSQL 어댑터 통합 시험 (`#[ignore]`: `scripts/verify-db.sh` 가 일회용 DB 로 돌린다).
//! `#[sqlx::test]` 가 시험마다 새 DB 를 만들고 `migrations/` 를 적용한다.

use living_world_domain::ids::AccountId;
use living_world_domain::world::{seed_rows, static_world, static_world_from_rows};
use living_world_protocol::{EventBody, EventSeq, StateVersion, WorldEvent};
use living_world_storage::{
    AccountStore, AdminAuditStore, AssignOutcome, CatalogStore, CharacterEvent, CharacterRecord,
    CharacterRegistry, DocRecord, JobRecord, NewAccount, NewSession, PersistedWorld, PgStorage,
    RoamerRecord, StorageError, WorldStorage,
};
use serde_json::json;
use sqlx::PgPool;

/// 시험 캐릭터 (기록의 주인).
const CHARACTER: u64 = 1;

fn event(seq: u64) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq + 1),
        text: format!("이벤트 {seq}"),
        staging: None,
        body: EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    }
}

fn stored(seq: u64) -> CharacterEvent {
    CharacterEvent {
        character_id: CHARACTER,
        event: event(seq),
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
                owner: None,
            },
            JobRecord {
                ordinal: 1,
                due: 200,
                kind: "move_arrival".into(),
                owner: Some(7),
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
        characters: vec![],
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
    assert!(
        storage
            .recent_events("dev", CHARACTER, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn commit_then_load_gives_the_same_world(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .commit("dev", &[stored(1), stored(2)], &world(2))
        .await
        .unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(world(2))));
    assert_eq!(storage.load("other").await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn later_commit_replaces_snapshot_jobs_and_roamers(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .commit("dev", &[stored(1)], &world(1))
        .await
        .unwrap();
    let mut next = world(2);
    next.jobs.truncate(1);
    next.roamers.clear();
    next.factions[0].doc = json!({"food": 99, "troops": 1});
    next.incidents.clear();
    storage.commit("dev", &[stored(2)], &next).await.unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(next)));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn events_come_back_in_seq_order_and_resend_is_harmless(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .commit("dev", &[stored(1), stored(2), stored(3)], &world(3))
        .await
        .unwrap();
    // 재시도: 같은 이벤트를 다시 보내도 중복이 생기지 않는다.
    storage
        .commit("dev", &[stored(3), stored(4)], &world(4))
        .await
        .unwrap();
    let after = storage
        .events_after("dev", CHARACTER, EventSeq(1), 10)
        .await
        .unwrap();
    assert_eq!(after, vec![event(2), event(3), event(4)]);
    let recent = storage.recent_events("dev", CHARACTER, 2).await.unwrap();
    assert_eq!(recent, vec![event(3), event(4)]);
    assert!(
        storage
            .events_after("dev", CHARACTER, EventSeq(4), 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn each_character_has_its_own_event_stream(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let other = |seq| CharacterEvent {
        character_id: 2,
        event: event(seq),
    };
    storage
        .commit("dev", &[stored(1), other(1), other(2)], &world(1))
        .await
        .unwrap();
    // 같은 순번이 캐릭터마다 있어도 충돌하지 않고, 재전송은 무해하다.
    storage
        .commit("dev", &[other(2), other(3)], &world(1))
        .await
        .unwrap();
    assert_eq!(
        storage.recent_events("dev", CHARACTER, 10).await.unwrap(),
        vec![event(1)]
    );
    assert_eq!(
        storage
            .events_after("dev", 2, EventSeq(1), 10)
            .await
            .unwrap(),
        vec![event(2), event(3)]
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn event_log_is_append_only(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    storage
        .commit("dev", &[stored(1)], &world(1))
        .await
        .unwrap();
    let update = sqlx::query("UPDATE world_events SET text = 'x'")
        .execute(&pool)
        .await;
    let delete = sqlx::query("DELETE FROM world_events").execute(&pool).await;
    assert!(update.is_err() && delete.is_err());
    assert_eq!(
        storage.recent_events("dev", CHARACTER, 5).await.unwrap(),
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
    let result = storage.commit("dev", &[stored(1)], &broken).await;
    assert!(matches!(result, Err(StorageError::Corrupt(_))));
    assert!(
        storage
            .recent_events("dev", CHARACTER, 5)
            .await
            .unwrap()
            .is_empty()
    );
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
        "unit_jobs",
        "training",
        "training_stages",
        "scenes",
        "dungeons",
        "drop_tables",
        "shops",
        "taverns",
        "npcs",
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

#[allow(clippy::unwrap_used)]
async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn applying_the_seed_is_idempotent_and_edits_leave_one_change_line(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    let mut seed = seed_rows().unwrap();
    let total: usize = seed.values().map(Vec::len).sum();

    let first = storage.apply_catalog(&seed, Some("c0ffee")).await.unwrap();
    assert_eq!((first.catalog_version, first.changes.len()), (1, total));
    assert_eq!(count(&pool, "catalog.items").await, 30);
    assert_eq!(count(&pool, "catalog.changes").await, total as i64);

    let again = storage.apply_catalog(&seed, Some("c0ffee")).await.unwrap();
    assert_eq!((again.catalog_version, again.changes.len()), (1, 0));
    assert_eq!(again.content_hash, first.content_hash);
    assert_eq!(count(&pool, "catalog.changes").await, total as i64);

    seed.get_mut("items").unwrap()[0].data["value"] = json!(777);
    let edited = storage.apply_catalog(&seed, Some("beef")).await.unwrap();
    assert_eq!((edited.catalog_version, edited.changes.len()), (2, 1));
    assert_ne!(edited.content_hash, first.content_hash);
    let (version, op, commit): (i32, String, Option<String>) =
        sqlx::query_as("SELECT version, op, source_commit FROM catalog.changes WHERE version > 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (version, op.as_str(), commit.as_deref()),
        (2, "update", Some("beef"))
    );
    let row_version: i32 = sqlx::query_scalar("SELECT version FROM catalog.items WHERE id = $1")
        .bind(&edited.changes[0].id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(row_version, 2);
    let (meta_version, meta_hash): (i32, String) =
        sqlx::query_as("SELECT catalog_version, content_hash FROM catalog.meta")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((meta_version, meta_hash), (2, edited.content_hash));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn a_row_missing_from_the_seed_is_retired_never_deleted(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    let mut seed = seed_rows().unwrap();
    storage.apply_catalog(&seed, None).await.unwrap();
    let gone = seed.get_mut("skills").unwrap().remove(0);

    let report = storage.apply_catalog(&seed, None).await.unwrap();
    assert_eq!(report.changes.len(), 1);
    assert_eq!(count(&pool, "catalog.skills").await, 12, "행은 남는다");
    let retired: bool =
        sqlx::query_scalar("SELECT retired_at IS NOT NULL FROM catalog.skills WHERE id = $1")
            .bind(&gone.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(retired);

    seed.get_mut("skills").unwrap().insert(0, gone.clone());
    storage.apply_catalog(&seed, None).await.unwrap();
    let retired: bool =
        sqlx::query_scalar("SELECT retired_at IS NOT NULL FROM catalog.skills WHERE id = $1")
            .bind(&gone.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!retired, "다시 나타나면 되살린다");
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn applying_the_catalog_does_not_touch_the_public_schema(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    storage.commit("w1", &[stored(1)], &world(1)).await.unwrap();
    let tables = [
        "world_events",
        "world_snapshots",
        "scheduler_jobs",
        "roamer_states",
    ];
    let mut before = Vec::new();
    for table in tables {
        before.push(count(&pool, table).await);
    }
    let public_tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    storage
        .apply_catalog(&seed_rows().unwrap(), None)
        .await
        .unwrap();

    let mut after = Vec::new();
    for table in tables {
        after.push(count(&pool, table).await);
    }
    assert_eq!(before, after);
    let public_after: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(public_tables, public_after);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn catalog_reader_can_select_but_not_write(pool: PgPool) {
    let storage = PgStorage::from_pool(pool.clone());
    storage
        .apply_catalog(&seed_rows().unwrap(), None)
        .await
        .unwrap();
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE catalog_reader")
        .execute(&mut *conn)
        .await
        .unwrap();
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM catalog.changes")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert!(rows > 0);
    assert!(
        sqlx::query("DELETE FROM catalog.items")
            .execute(&mut *conn)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("SELECT count(*) FROM world_snapshots")
            .fetch_one(&mut *conn)
            .await
            .is_err(),
        "public 은 읽을 수 없다"
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn db_rows_build_the_same_static_world_as_the_seed(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    storage
        .apply_catalog(&seed_rows().unwrap(), None)
        .await
        .unwrap();
    let snapshot = storage.load_catalog().await.unwrap();
    let from_db = static_world_from_rows(&snapshot.world_rows()).unwrap();
    assert_eq!(from_db, static_world().unwrap());
    assert_eq!(snapshot.catalog_version, 1);
    assert_eq!(snapshot.content_hash.len(), 64);
}

fn command(key: &str) -> living_world_storage::NewCommand {
    living_world_storage::NewCommand {
        world_id: "dev".into(),
        kind: "settle_due".into(),
        payload: json!({}),
        idempotency_key: key.into(),
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn command_queue_dedupes_leases_and_commits_once(pool: PgPool) {
    use living_world_storage::{CommandQueue, CommandState, Submitted};
    let queue = PgStorage::from_pool(pool);
    let first = queue.submit(command("t1"), 0).await.unwrap();
    assert!(matches!(first, Submitted::Queued(_)));
    assert!(matches!(
        queue.submit(command("t1"), 1).await.unwrap(),
        Submitted::Duplicate(_)
    ));
    let mine = queue.claim("dev", "a", 100, 0).await.unwrap().unwrap();
    assert!(queue.claim("dev", "b", 100, 50).await.unwrap().is_none());
    assert!(queue.heartbeat(mine.id, "a", 100, 60).await.unwrap());
    // lease 만료 뒤 다른 처리자가 가져가면 먼저 집은 쪽은 끝낼 수 없다.
    let taken = queue.claim("dev", "b", 100, 200).await.unwrap().unwrap();
    assert_eq!((taken.id, taken.attempts), (mine.id, 2));
    assert!(
        !queue
            .complete(mine.id, "a", false, json!({}), 201)
            .await
            .unwrap()
    );
    assert!(
        queue
            .complete(taken.id, "b", false, json!({"status": "done"}), 202)
            .await
            .unwrap()
    );
    assert!(
        !queue
            .complete(taken.id, "b", false, json!({}), 203)
            .await
            .unwrap()
    );
    assert_eq!(
        queue.state(taken.id).await.unwrap(),
        Some(CommandState::Done)
    );
    assert_eq!(queue.purge_finished(1_000).await.unwrap(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn command_queue_gives_up_after_max_attempts(pool: PgPool) {
    use living_world_storage::{CommandQueue, CommandState, MAX_ATTEMPTS, Submitted};
    let queue = PgStorage::from_pool(pool);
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

fn with_characters(mut world: PersistedWorld, ids: &[u64]) -> PersistedWorld {
    world.characters = ids
        .iter()
        .map(|id| CharacterRecord {
            character_id: *id,
            doc: json!({"character": {"hp": id}}),
            owner: None,
        })
        .collect();
    world
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn characters_are_saved_and_loaded_one_row_each_without_an_owner(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let saved = with_characters(world(1), &[1_000_001, 1_000_009]);
    storage.commit("dev", &[stored(1)], &saved).await.unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(saved)));
    let all = storage.characters("dev").await.unwrap();
    assert_eq!(
        all.iter()
            .map(|c| (c.character_id, c.owner.clone()))
            .collect::<Vec<_>>(),
        vec![(1_000_001, None), (1_000_009, None)]
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn a_world_saved_before_characters_existed_loads_with_none_and_gains_rows_later(
    pool: PgPool,
) {
    let storage = PgStorage::from_pool(pool);
    // 옛 엔진의 저장: 개인 상태는 월드 문서 안에 있고 캐릭터 행이 없다.
    storage
        .commit("dev", &[stored(1)], &world(1))
        .await
        .unwrap();
    assert!(
        storage
            .load("dev")
            .await
            .unwrap()
            .unwrap()
            .characters
            .is_empty()
    );
    assert!(storage.characters("dev").await.unwrap().is_empty());
    // 새 엔진의 첫 저장이 그 캐릭터를 행으로 옮긴다. 월드 문서는 지워지지 않고 그대로다.
    let next = with_characters(world(2), &[1_000_001]);
    storage.commit("dev", &[stored(2)], &next).await.unwrap();
    assert_eq!(storage.load("dev").await.unwrap(), Some(sorted(next)));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn saving_state_again_keeps_the_owner_and_assign_never_takes_over(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let (alice, bob) = (AccountId::new("acc_alice"), AccountId::new("acc_bob"));
    storage
        .commit("dev", &[stored(1)], &with_characters(world(1), &[7, 8]))
        .await
        .unwrap();
    assert_eq!(
        storage.assign_owner("dev", 7, &alice).await.unwrap(),
        AssignOutcome::Assigned
    );
    assert_eq!(
        storage.assign_owner("dev", 7, &alice).await.unwrap(),
        AssignOutcome::AlreadyOwned
    );
    assert_eq!(
        storage.assign_owner("dev", 7, &bob).await.unwrap(),
        AssignOutcome::OwnedByOther
    );
    assert_eq!(
        storage.assign_owner("dev", 99, &bob).await.unwrap(),
        AssignOutcome::NoSuchCharacter
    );
    // 상태를 다시 저장해도 소유는 그대로, 소유 없는 캐릭터는 여전히 소유 없음.
    storage
        .commit("dev", &[stored(2)], &with_characters(world(2), &[7, 8]))
        .await
        .unwrap();
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    assert!(storage.owned_by("dev", &bob).await.unwrap().is_empty());
    let all = storage.characters("dev").await.unwrap();
    assert_eq!(all[1].owner, None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn claim_binds_once_and_audits_every_attempt(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let (alice, bob) = (AccountId::new("acc_alice"), AccountId::new("acc_bob"));
    storage
        .commit("dev", &[stored(1)], &with_characters(world(1), &[7]))
        .await
        .unwrap();
    for (who, id, expected) in [
        (&alice, 7, AssignOutcome::Assigned),
        (&alice, 7, AssignOutcome::AlreadyOwned),
        (&bob, 7, AssignOutcome::OwnedByOther),
        (&bob, 99, AssignOutcome::NoSuchCharacter),
    ] {
        assert_eq!(
            storage.claim_character("dev", id, who, 5).await.unwrap(),
            expected
        );
    }
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    let entries = storage.audit_entries("dev", 10).await.unwrap();
    let outcomes: Vec<_> = entries
        .iter()
        .map(|e| e.detail["outcome"].clone())
        .collect();
    assert_eq!(
        outcomes,
        [
            json!("no_such_character"),
            json!("owned_by_other"),
            json!("already_owned"),
            json!("assigned")
        ]
    );
    assert_eq!(entries[3].action, "claim_character");
    assert_eq!(storage.audit_entries("dev", 2).await.unwrap().len(), 2);
}

fn session_for(byte: u8, expires_at_ms: u64) -> NewSession {
    NewSession {
        token_hash: [byte; 32],
        expires_at_ms,
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn accounts_sessions_and_recovery_follow_the_port_contract(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let account = AccountId::new("acc_1");
    let new = NewAccount {
        id: account.clone(),
        recovery_lookup: "ABCDEFGHJK".into(),
        recovery_hash: "$argon2id$stub".into(),
        session: session_for(1, 1_000),
    };
    storage.create_account(&new, 10).await.unwrap();
    // 복구 열쇠는 하나뿐이고, 계정 ID 도 하나뿐이다 (두 번째 생성은 거절, 첫 계정은 그대로).
    assert!(storage.create_account(&new, 10).await.is_err());
    let recovery = storage.recovery_of("ABCDEFGHJK").await.unwrap().unwrap();
    assert_eq!(
        (recovery.account, recovery.hash),
        (account.clone(), "$argon2id$stub".to_owned())
    );
    assert!(storage.recovery_of("NOSUCHKEY0").await.unwrap().is_none());

    let first = storage.session(&[1; 32], 500).await.unwrap().unwrap();
    assert_eq!(
        (
            first.account.clone(),
            first.last_used_ms,
            first.expires_at_ms
        ),
        (account.clone(), 10, 1_000)
    );
    assert!(
        storage.session(&[1; 32], 1_000).await.unwrap().is_none(),
        "만료 시각에 만료"
    );
    assert!(storage.session(&[9; 32], 500).await.unwrap().is_none());

    // 슬라이딩.
    storage.extend_session(&[1; 32], 900, 5_000).await.unwrap();
    let slid = storage.session(&[1; 32], 2_000).await.unwrap().unwrap();
    assert_eq!((slid.last_used_ms, slid.expires_at_ms), (900, 5_000));

    // 복구: 같은 계정에 세션을 더하고, 만료된 행을 치운다.
    storage
        .open_session(&account, &session_for(2, 100), 20)
        .await
        .unwrap();
    storage
        .open_session(&account, &session_for(3, 9_000), 6_000)
        .await
        .unwrap();
    assert!(
        storage.session(&[2; 32], 0).await.unwrap().is_none(),
        "만료 행은 치워졌다"
    );
    assert!(
        storage.session(&[1; 32], 0).await.unwrap().is_none(),
        "이것도 5000 에 만료돼 치워졌다"
    );
    assert_eq!(
        storage
            .session(&[3; 32], 6_001)
            .await
            .unwrap()
            .unwrap()
            .account,
        account
    );

    assert!(storage.close_session(&[3; 32]).await.unwrap());
    assert!(!storage.close_session(&[3; 32]).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn a_new_character_row_takes_its_owner_once_and_later_saves_never_change_it(pool: PgPool) {
    let storage = PgStorage::from_pool(pool);
    let (alice, bob) = (AccountId::new("acc_alice"), AccountId::new("acc_bob"));
    let mut saved = with_characters(world(1), &[7]);
    saved.characters[0].owner = Some(alice.clone());
    storage.commit("dev", &[stored(1)], &saved).await.unwrap();
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    saved.characters[0].owner = Some(bob.clone());
    storage.commit("dev", &[stored(2)], &saved).await.unwrap();
    assert_eq!(storage.owned_by("dev", &alice).await.unwrap(), vec![7]);
    assert!(storage.owned_by("dev", &bob).await.unwrap().is_empty());
}
