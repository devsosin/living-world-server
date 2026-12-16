//! AI 사용량 내보내기 (SRV-177): 호출 경로가 쌓은 일 합계를 주기적으로 저장소에 더한다.
//! 호출 경로는 저장소를 기다리지 않는다. 실패하면 행을 되돌려 다음 주기에 다시 보낸다 (더하기라 한 번만 반영된다).

use std::sync::Arc;
use std::time::Duration;

use living_world_ai_client::AiTelemetry;
use living_world_storage::{AiUsageStore, AiWorkerStatusStore};
use tokio::task::JoinHandle;
use tokio::time::{self, MissedTickBehavior};

/// 내보내기 주기.
const FLUSH_EVERY: Duration = Duration::from_secs(30);

/// 쌓인 합계를 한 번 내보낸다. 보낸 행 수 (실패하면 되돌리고 오류 로그).
pub async fn flush(telemetry: &AiTelemetry, store: &dyn AiUsageStore, world_id: &str) -> usize {
    let rows = telemetry.drain_usage();
    if rows.is_empty() {
        return 0;
    }
    match store.add_ai_usage(world_id, &rows).await {
        Ok(()) => rows.len(),
        Err(error) => {
            tracing::error!(%error, rows = rows.len(), "AI 사용량 저장 실패: 다음 주기에 다시 보낸다");
            telemetry.restore_usage(rows);
            0
        }
    }
}

/// 지금의 계측 스냅샷(차단기·예산·계층별 호출·지연)을 상태 행으로 보고한다 (SRV-345, D-900). 엔진 `GET /api/ai/status` 가 읽어 합친다.
/// 실패해도 진행을 막지 않고 다음 확인에서 다시 보고한다.
pub async fn report_status(
    telemetry: &AiTelemetry,
    store: &dyn AiWorkerStatusStore,
    world_id: &str,
    now_ms: u64,
) {
    if let Err(error) = store
        .put_ai_worker_status(world_id, now_ms, &telemetry.status())
        .await
    {
        tracing::warn!(%error, "ai-worker 상태를 보고하지 못했다 (다음에 다시 보고한다)");
    }
}

/// 주기 내보내기 태스크를 띄운다. 끝낼 때는 `abort` 한 뒤 `flush` 를 한 번 더 부른다.
pub fn spawn_flusher(
    telemetry: AiTelemetry,
    store: Arc<dyn AiUsageStore>,
    world_id: String,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = time::interval(FLUSH_EVERY);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            flush(&telemetry, store.as_ref(), &world_id).await;
        }
    })
}

#[cfg(test)]
mod tests;
