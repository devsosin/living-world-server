//! 운영 저장소 시험 (SRV-78): 일시정지 상태·감사 기록·이벤트 로그 조회. 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_protocol::{EventBody, EventSeq, StateChangeCause, StateVersion, WorldEvent};
use living_world_storage::{
    AdminAuditStore, AuditQuery, CharacterEvent, EVENT_CANCEL_ACTION, LogQuery, MemoryStorage,
    OpsStore, PersistedWorld, PgStorage, WORLD_PAUSE_ACTION, WORLD_RESUME_ACTION, WorldStorage,
};
use serde_json::json;
use sqlx::PgPool;

fn stored(character_id: u64, seq: u64, body: EventBody) -> CharacterEvent {
    CharacterEvent {
        character_id,
        event: WorldEvent {
            seq: EventSeq(seq),
            state_version: StateVersion(seq + 1),
            text: format!("{character_id}-{seq}"),
            staging: None,
            body,
        },
    }
}

fn moved() -> EventBody {
    EventBody::MoveCompleted {
        location: None,
        point: None,
    }
}

fn baseline() -> PersistedWorld {
    PersistedWorld {
        last_seq: 3,
        state_version: 4,
        game_time: 100,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 5,
        state: json!({}),
        jobs: vec![],
        roamers: vec![],
        factions: vec![],
        territories: vec![],
        incidents: vec![],
        characters: vec![],
    }
}

async fn pause_scenario(store: &impl OpsStore) {
    assert_eq!(store.pause_state("w").await.unwrap(), None);
    // 한 번도 멈춘 적 없는 월드를 재개해도 바뀐 것이 없고 감사도 없다.
    assert!(!store.set_paused("w", false, 10, None).await.unwrap());
    assert!(store.audit_entries("w", 10).await.unwrap().is_empty());

    assert!(store.set_paused("w", true, 20, Some("점검")).await.unwrap());
    let state = store.pause_state("w").await.unwrap().unwrap();
    assert!(state.paused);
    assert_eq!(state.changed_at_ms, 20);
    // 같은 상태를 되풀이하면 아무것도 쓰지 않는다.
    assert!(!store.set_paused("w", true, 25, None).await.unwrap());
    assert_eq!(
        store.pause_state("w").await.unwrap().unwrap().changed_at_ms,
        20
    );

    assert!(store.set_paused("w", false, 30, None).await.unwrap());
    assert!(!store.pause_state("w").await.unwrap().unwrap().paused);
    assert_eq!(store.pause_state("other").await.unwrap(), None);

    // 바뀐 두 번만 같은 때 한 줄씩 감사에 남는다.
    let audit = store.audit_entries("w", 10).await.unwrap();
    let names: Vec<&str> = audit.iter().map(|entry| entry.action.as_str()).collect();
    assert_eq!(names, [WORLD_RESUME_ACTION, WORLD_PAUSE_ACTION]);
    assert_eq!(audit[1].at_ms, 20);
    assert_eq!(audit[1].subject, "w");
    assert_eq!(audit[1].detail["reason"], "점검");
    assert_eq!(audit[0].detail["reason"], json!(null));
}

async fn audit_scenario(store: &impl OpsStore) {
    store
        .record_audit(
            "w",
            100,
            EVENT_CANCEL_ACTION,
            "evt_1",
            &json!({"reason": "a"}),
        )
        .await
        .unwrap();
    store
        .record_audit("w", 200, "chat_mute", "7", &json!({}))
        .await
        .unwrap();
    store
        .record_audit(
            "w",
            300,
            "claim_character",
            "ana",
            &json!({"character_id": 7}),
        )
        .await
        .unwrap();
    store
        .record_audit("w", 400, EVENT_CANCEL_ACTION, "evt_2", &json!({}))
        .await
        .unwrap();
    store
        .record_audit("other", 500, "chat_mute", "7", &json!({}))
        .await
        .unwrap();

    let page = |query: AuditQuery| async move { store.audit_page("w", &query).await.unwrap() };
    let subjects = |lines: &[living_world_storage::AuditEntry]| {
        lines.iter().map(|l| l.subject.clone()).collect::<Vec<_>>()
    };
    let all = page(AuditQuery {
        limit: 10,
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&all), ["evt_2", "ana", "7", "evt_1"]);

    // before_id 로 넘긴다.
    let first = page(AuditQuery {
        limit: 2,
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&first), ["evt_2", "ana"]);
    let next = page(AuditQuery {
        limit: 2,
        before_id: Some(first[1].id),
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&next), ["7", "evt_1"]);
    assert!(
        page(AuditQuery {
            limit: 0,
            ..AuditQuery::default()
        })
        .await
        .is_empty()
    );

    // 종류·캐릭터(대상이거나 detail.character_id)·시간.
    let cancels = page(AuditQuery {
        limit: 10,
        action: Some(EVENT_CANCEL_ACTION.into()),
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&cancels), ["evt_2", "evt_1"]);
    let of_seven = page(AuditQuery {
        limit: 10,
        character_id: Some(7),
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&of_seven), ["ana", "7"]);
    let window = page(AuditQuery {
        limit: 10,
        from_ms: Some(200),
        to_ms: Some(400),
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&window), ["ana", "7"]);
    let combined = page(AuditQuery {
        limit: 10,
        action: Some("chat_mute".into()),
        character_id: Some(7),
        ..AuditQuery::default()
    })
    .await;
    assert_eq!(subjects(&combined), ["7"]);
}

/// 두 캐릭터의 기록을 따로 저장해(저장 시각이 갈린다) 섞어 읽을 수 있게 한다.
async fn seed_log(store: &(impl OpsStore + WorldStorage)) {
    store
        .commit(
            "w",
            &[
                stored(1, 1, moved()),
                stored(
                    1,
                    2,
                    EventBody::StateChanged {
                        cause: StateChangeCause::Rested { hp: 1, mp: 1 },
                    },
                ),
            ],
            &baseline(),
        )
        .await
        .unwrap();
    store
        .commit("w", &[stored(2, 1, moved())], &baseline())
        .await
        .unwrap();
    store
        .commit("other", &[stored(1, 1, moved())], &baseline())
        .await
        .unwrap();
}

async fn log_paging(store: &(impl OpsStore + WorldStorage)) {
    seed_log(store).await;

    let all = store
        .event_log(
            "w",
            &LogQuery {
                limit: 10,
                ..LogQuery::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(all.len(), 3);
    // 최신 순: (저장 시각, 캐릭터, 순번) 내림차순이라 뒤에 저장한 것이 앞이다.
    let keys: Vec<_> = all
        .iter()
        .map(|l| (l.character_id, l.event.seq.0))
        .collect();
    assert_eq!(keys[0], (2, 1));
    assert!(
        all.windows(2)
            .all(|w| w[0].cursor().at_us >= w[1].cursor().at_us)
    );

    // 한 줄씩 넘기면 전체와 같다.
    let mut paged = Vec::new();
    let mut before = None;
    loop {
        let page = store
            .event_log(
                "w",
                &LogQuery {
                    limit: 1,
                    before,
                    ..LogQuery::default()
                },
            )
            .await
            .unwrap();
        let Some(line) = page.first() else { break };
        before = Some(line.cursor());
        paged.push(line.clone());
    }
    assert_eq!(paged, all);
}

async fn log_filters(store: &(impl OpsStore + WorldStorage)) {
    seed_log(store).await;
    // 캐릭터·종류·시간 필터.
    let mine = store
        .event_log(
            "w",
            &LogQuery {
                limit: 10,
                character_id: Some(1),
                ..LogQuery::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        mine.iter().map(|l| l.event.seq.0).collect::<Vec<_>>(),
        [2, 1]
    );
    let changed = store
        .event_log(
            "w",
            &LogQuery {
                limit: 10,
                kind: Some("state_changed".into()),
                ..LogQuery::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].event.seq.0, 2);
    let none = store
        .event_log(
            "w",
            &LogQuery {
                limit: 10,
                to_ms: Some(1),
                ..LogQuery::default()
            },
        )
        .await
        .unwrap();
    assert!(none.is_empty());
    let recent = store
        .event_log(
            "w",
            &LogQuery {
                limit: 10,
                from_ms: Some(1),
                ..LogQuery::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(recent.len(), 3);
    assert_eq!(
        store
            .event_log(
                "w",
                &LogQuery {
                    limit: 10,
                    character_id: Some(9),
                    ..LogQuery::default()
                }
            )
            .await
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn memory_pause_state_and_audit() {
    pause_scenario(&MemoryStorage::new()).await;
}

#[tokio::test]
async fn memory_audit_page_filters() {
    audit_scenario(&MemoryStorage::new()).await;
}

#[tokio::test]
async fn memory_event_log_filters_and_pages() {
    log_paging(&MemoryStorage::new()).await;
    log_filters(&MemoryStorage::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_pause_state_and_audit(pool: PgPool) {
    pause_scenario(&PgStorage::from_pool(pool)).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_audit_page_filters(pool: PgPool) {
    audit_scenario(&PgStorage::from_pool(pool)).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_event_log_filters_and_pages(pool: PgPool) {
    log_paging(&PgStorage::from_pool(pool.clone())).await;
    log_filters(&PgStorage::from_pool(pool)).await;
}

/// 감사와 상태가 한 트랜잭션이다: 감사 쓰기가 실패하면 상태도 바뀌지 않는다.
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_pause_is_rolled_back_with_a_failed_audit(pool: PgPool) {
    let store = PgStorage::from_pool(pool.clone());
    sqlx::query("ALTER TABLE admin_audit ADD CONSTRAINT never CHECK (action <> 'world_pause')")
        .execute(&pool)
        .await
        .unwrap();
    assert!(store.set_paused("w", true, 5, None).await.is_err());
    assert!(
        !store
            .pause_state("w")
            .await
            .unwrap()
            .is_some_and(|s| s.paused)
    );
    assert!(store.audit_entries("w", 10).await.unwrap().is_empty());
}
