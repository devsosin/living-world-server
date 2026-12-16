//! NPC 기억 저장소 시험 (SRV-349): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_storage::{MemoryNpcMemory, NpcMemoryRecord, NpcMemoryStore, PgStorage};
use sqlx::PgPool;

fn record(npc: &str, talks: u32, notes: &[&str], counted: Option<&str>) -> NpcMemoryRecord {
    NpcMemoryRecord {
        npc_id: npc.into(),
        talks,
        notes: notes.iter().map(|n| (*n).to_owned()).collect(),
        counted: counted.map(str::to_owned),
    }
}

async fn scenario(store: &dyn NpcMemoryStore) {
    assert!(store.npc_memories("w").await.unwrap().is_empty());
    store
        .save_npc_memories(
            "w",
            &[
                record("b", 1, &[], Some("d1")),
                record("a", 2, &["메모"], None),
            ],
        )
        .await
        .unwrap();
    // 같은 NPC 는 덮어쓰고, 다른 월드는 섞이지 않는다.
    store
        .save_npc_memories("w", &[record("b", 3, &["가", "나"], Some("d3"))])
        .await
        .unwrap();
    store
        .save_npc_memories("other", &[record("a", 9, &[], None)])
        .await
        .unwrap();
    let loaded = store.npc_memories("w").await.unwrap();
    assert_eq!(
        loaded,
        vec![
            record("a", 2, &["메모"], None),
            record("b", 3, &["가", "나"], Some("d3"))
        ]
    );
}

#[tokio::test]
async fn memory_saves_overwrites_and_loads_per_world() {
    scenario(&MemoryNpcMemory::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_saves_overwrites_and_loads_per_world(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
