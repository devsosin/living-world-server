use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use living_world_protocol::{AiLayer, AiMode, AiUsageRow};
use living_world_storage::{MemoryAiUsage, StorageError};

use super::*;

/// 처음 한 번 실패하는 저장소.
#[derive(Debug, Default)]
struct Flaky {
    inner: MemoryAiUsage,
    failed: AtomicBool,
}

#[async_trait]
impl AiUsageStore for Flaky {
    async fn add_ai_usage(&self, world_id: &str, rows: &[AiUsageRow]) -> Result<(), StorageError> {
        if !self.failed.swap(true, Ordering::SeqCst) {
            return Err(StorageError::Database("down".into()));
        }
        self.inner.add_ai_usage(world_id, rows).await
    }

    async fn ai_usage(
        &self,
        world_id: &str,
        from_day: &str,
        to_day: &str,
    ) -> Result<Vec<AiUsageRow>, StorageError> {
        self.inner.ai_usage(world_id, from_day, to_day).await
    }
}

#[tokio::test]
async fn a_failed_flush_is_retried_and_counted_once() {
    let telemetry = AiTelemetry::new(AiMode::Mock, 1000);
    telemetry.record_fallback(AiLayer::Chief);
    let store = Flaky::default();
    assert_eq!(flush(&telemetry, &store, "w").await, 0);
    assert_eq!(flush(&telemetry, &store, "w").await, 1);
    assert_eq!(flush(&telemetry, &store, "w").await, 0);
    let rows = store
        .ai_usage("w", "0000-01-01", "9999-12-31")
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].totals.fallbacks, 1);
}

#[tokio::test]
async fn the_status_report_lands_in_the_store_with_its_time() {
    use living_world_ai_client::CallRecord;
    use living_world_protocol::{AiLayer, Breaker};
    use living_world_storage::{AiWorkerStatusStore, MemoryAiWorkerStatus};

    let telemetry = AiTelemetry::default();
    telemetry.record_call(
        AiLayer::Individual,
        CallRecord {
            tokens_in: 10,
            tokens_out: 5,
            latency_ms: 40,
        },
    );
    telemetry.set_breaker(Breaker::Open);
    let store = MemoryAiWorkerStatus::new();
    report_status(&telemetry, &store, "w", 1234).await;
    let (at, status) = store.ai_worker_status("w").await.unwrap().unwrap();
    assert_eq!(at, 1234);
    assert_eq!(status.breaker, Breaker::Open);
    assert_eq!(status.by_layer[&AiLayer::Individual].calls, 1);
    assert!(store.ai_worker_status("other").await.unwrap().is_none());
}
