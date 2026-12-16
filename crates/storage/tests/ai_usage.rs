//! AI 사용량 저장소 시험 (SRV-177): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_protocol::{AiLayer, AiUsageRow, UsageTotals};
use living_world_storage::{AiUsageStore, MemoryAiUsage, PgStorage};
use sqlx::PgPool;

fn row(day: &str, layer: AiLayer, calls: u64, cost: u64, max: u64) -> AiUsageRow {
    AiUsageRow {
        day: day.into(),
        layer,
        provider: "openai".into(),
        model: "m".into(),
        mode: "live".into(),
        totals: UsageTotals {
            calls,
            tokens_in: calls * 100,
            tokens_out: calls * 10,
            cost_micro_usd: cost,
            latency_ms_sum: max * calls,
            latency_ms_max: max,
            ..UsageTotals::default()
        },
    }
}

async fn scenario(store: &dyn AiUsageStore) {
    store
        .add_ai_usage(
            "w",
            &[
                row("2026-12-15", AiLayer::World, 1, 500, 90),
                row("2026-12-16", AiLayer::World, 2, 1000, 40),
            ],
        )
        .await
        .unwrap();
    // 같은 키는 더하고 지연 최댓값은 큰 쪽이 남는다.
    store
        .add_ai_usage("w", &[row("2026-12-16", AiLayer::World, 1, 300, 70)])
        .await
        .unwrap();
    store
        .add_ai_usage("other", &[row("2026-12-16", AiLayer::Chief, 9, 9, 9)])
        .await
        .unwrap();
    let today = store
        .ai_usage("w", "2026-12-16", "2026-12-16")
        .await
        .unwrap();
    assert_eq!(today.len(), 1);
    assert_eq!(today[0].totals.calls, 3);
    assert_eq!(today[0].totals.cost_micro_usd, 1300);
    assert_eq!(today[0].totals.latency_ms_max, 70);
    let month = store
        .ai_usage("w", "2026-12-01", "2026-12-31")
        .await
        .unwrap();
    assert_eq!(month.iter().map(|r| r.totals.calls).sum::<u64>(), 4);
    assert_eq!(month[0].day, "2026-12-15");
}

#[tokio::test]
async fn memory_adds_and_reads_by_range() {
    scenario(&MemoryAiUsage::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_adds_and_reads_by_range(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
