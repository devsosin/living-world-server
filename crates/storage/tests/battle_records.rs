//! 전투 기록 저장소 시험 (SRV-151): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_storage::{
    BattleRecord, BattleRecordMeta, BattleRecordStore, MemoryBattleRecords, PgStorage,
    RetentionLimits,
};
use serde_json::json;
use sqlx::PgPool;

const LIMITS: RetentionLimits = RetentionLimits {
    normal: 20,
    protected: 10,
};

fn record(battle_id: u64, character_id: u64, highlight: bool, ended_at_ms: i64) -> BattleRecord {
    BattleRecord {
        meta: BattleRecordMeta {
            battle_id,
            character_id,
            ended_at_ms,
            rule_version: 15,
            protocol_version: 1,
            format_version: 1,
            units: 4,
            ticks: 30,
            result: json!({"type": "draw"}),
            summary: "무승부".into(),
            highlight,
            place: Some(json!({"x": 1.0, "y": 2.0, "region": "숲"})),
            size_bytes: 0,
        },
        payload: vec![1, 2, 3, battle_id as u8],
        seed_log: vec![9, 9],
    }
}

async fn ids(store: &dyn BattleRecordStore, character: u64) -> Vec<u64> {
    let metas = store
        .list_battle_records("dev", character, None, 100)
        .await
        .unwrap();
    metas.iter().map(|m| m.battle_id).collect()
}

async fn scenario(store: &dyn BattleRecordStore) {
    // 일반 25건 → 최근 20건만 남는다 (오래된 것부터 지워진다).
    for id in 1..=25 {
        store
            .save_battle_record("dev", &record(id, 7, false, 1_000 + id as i64), LIMITS)
            .await
            .unwrap();
    }
    assert_eq!(ids(store, 7).await, (6..=25).rev().collect::<Vec<_>>());
    // 보호 슬롯은 따로 센다: 12건 → 최근 10건, 일반 20건은 그대로.
    for id in 100..112 {
        store
            .save_battle_record("dev", &record(id, 7, true, 2_000), LIMITS)
            .await
            .unwrap();
    }
    let all = ids(store, 7).await;
    assert_eq!(all.len(), 30);
    assert!(all.contains(&111) && !all.contains(&101) && all.contains(&102));
    assert!(all.contains(&6) && all.contains(&25));
    // 다른 캐릭터의 기록은 건드리지 않는다.
    store
        .save_battle_record("dev", &record(500, 8, false, 1_000), LIMITS)
        .await
        .unwrap();
    assert_eq!(ids(store, 8).await, vec![500]);
    // 쪽 나누기: before 보다 작은 것만, 최신순.
    let page = store
        .list_battle_records("dev", 7, Some(20), 3)
        .await
        .unwrap();
    assert_eq!(
        page.iter().map(|m| m.battle_id).collect::<Vec<_>>(),
        vec![19, 18, 17]
    );
    // 본문·메타·seed_log 를 따로 읽는다. 목록 메타에 크기와 장소가 있다.
    let (meta, payload) = store.battle_record("dev", 25).await.unwrap().unwrap();
    assert_eq!(payload, vec![1, 2, 3, 25]);
    assert_eq!(meta.size_bytes, 4);
    assert_eq!(
        meta.place,
        Some(json!({"x": 1.0, "y": 2.0, "region": "숲"}))
    );
    assert_eq!(
        store.battle_seed_log("dev", 25).await.unwrap(),
        Some(vec![9, 9])
    );
    assert!(store.battle_record("dev", 1).await.unwrap().is_none());
    assert!(store.battle_record("other", 25).await.unwrap().is_none());
    // 기간 정리: 기준보다 이른 기록만 지운다 (일반 1006..1009 4건, 보호 2000, 캐릭터 8 의 1000).
    let removed = store.prune_battle_records(1_010).await.unwrap();
    assert_eq!(removed, 4 + 1);
    assert!(store.battle_record("dev", 500).await.unwrap().is_none());
    assert_eq!(ids(store, 7).await.len(), 30 - 4);
    // 캐릭터가 지워지면 기록도 지운다.
    assert_eq!(
        store
            .delete_character_battle_records("dev", 7)
            .await
            .unwrap(),
        26
    );
    assert!(ids(store, 7).await.is_empty());
}

#[tokio::test]
async fn memory_keeps_the_newest_per_slot_and_prunes_by_age() {
    scenario(&MemoryBattleRecords::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "DB 필요: scripts/verify-db.sh"]
async fn postgres_keeps_the_newest_per_slot_and_prunes_by_age(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
