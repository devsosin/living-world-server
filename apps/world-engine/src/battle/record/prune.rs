//! 보관 기간이 지난 기록 정리.

use std::sync::Arc;
use std::time::Duration;

use living_world_storage::{BattleRecordStore, StorageError};
use tokio::time::interval;

use super::constants::{DAY_MS, PRUNE_INTERVAL_SECONDS, RETAIN_DAYS};
use crate::clock::Clock;

/// 보관 기간(90일)이 지난 기록을 지운다. 지운 수.
///
/// # Errors
/// 저장소 오류.
pub async fn prune_expired(
    records: &dyn BattleRecordStore,
    now_ms: i64,
) -> Result<u64, StorageError> {
    records
        .prune_battle_records(now_ms - RETAIN_DAYS as i64 * DAY_MS)
        .await
}

/// 하루에 한 번 보관 기간이 지난 기록을 지운다 (tokio 런타임 안에서 부른다).
/// 설계는 `scheduler-worker` 의 일일 작업이지만 그 앱에는 아직 저장소 연결이 없어 엔진이 맡는다 (follow-up 이슈).
pub fn spawn_pruner(records: Arc<dyn BattleRecordStore>, clock: Arc<dyn Clock>) {
    tokio::spawn(async move {
        let mut daily = interval(Duration::from_secs(PRUNE_INTERVAL_SECONDS));
        loop {
            daily.tick().await;
            let now_ms = i64::try_from(clock.now().server_time_ms).unwrap_or(i64::MAX);
            match prune_expired(records.as_ref(), now_ms).await {
                Ok(removed) => tracing::info!(removed, "만료된 전투 기록을 지웠다"),
                Err(error) => tracing::error!(%error, "전투 기록 정리에 실패했다"),
            }
        }
    });
}
