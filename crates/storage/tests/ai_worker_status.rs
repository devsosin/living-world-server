//! ai-worker 상태 보고 저장소 시험 (SRV-345): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use living_world_protocol::{AiBudget, AiMode, AiStatus, Breaker};
use living_world_storage::{AiWorkerStatusStore, MemoryAiWorkerStatus, PgStorage};
use sqlx::PgPool;

fn status(breaker: Breaker, used: u64) -> AiStatus {
    AiStatus {
        mode: AiMode::Live,
        breaker,
        budget: AiBudget { used, limit: 1000 },
        by_layer: BTreeMap::new(),
        providers: Default::default(),
        provider_auth: Default::default(),
        provider_skip: Default::default(),
        worker: None,
    }
}

async fn scenario(store: &dyn AiWorkerStatusStore) {
    assert!(store.ai_worker_status("w").await.unwrap().is_none());
    store
        .put_ai_worker_status("w", 100, &status(Breaker::Closed, 1))
        .await
        .unwrap();
    store
        .put_ai_worker_status("w", 200, &status(Breaker::Open, 9))
        .await
        .unwrap();
    store
        .put_ai_worker_status("other", 5, &status(Breaker::Closed, 0))
        .await
        .unwrap();
    // 월드마다 최신 한 건만 남는다.
    assert_eq!(
        store.ai_worker_status("w").await.unwrap(),
        Some((200, status(Breaker::Open, 9)))
    );
}

#[tokio::test]
async fn memory_keeps_only_the_latest_report_per_world() {
    scenario(&MemoryAiWorkerStatus::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_keeps_only_the_latest_report_per_world(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
