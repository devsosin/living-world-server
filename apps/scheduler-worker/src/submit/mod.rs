//! 제출 루프: 간격마다 `settle_due` 를 한 번 넣고 오래된 끝난 행을 가끔 지운다.

use std::time::{SystemTime, UNIX_EPOCH};

use living_world_protocol::Command;
use living_world_storage::{CommandQueue, NewCommand, PgStorage, StorageError, Submitted};
use tokio::signal;
use tokio::time::{MissedTickBehavior, interval};

use crate::config::Config;
use crate::prune::prune_if_due;

/// 끝난 행을 지우는 주기 (제출 횟수).
const PURGE_EVERY_TICKS: u64 = 60;

/// 끝난 지 이만큼 지난 행만 지운다 (실제 밀리초). 멱등 키는 구간별이라 지워도 중복 제출이 되지 않는다.
const KEEP_FINISHED_MS: u64 = 10 * 60 * 1_000;

/// DB 에 연결해 종료 신호(Ctrl-C, SIGTERM)까지 제출한다.
///
/// # Errors
/// DB 연결·마이그레이션 오류. 제출 중 오류는 경고만 남기고 다음 간격에 다시 한다.
pub async fn run(config: Config) -> Result<(), StorageError> {
    let storage = PgStorage::connect(&config.database_url).await?;
    // 마이그레이션은 멱등이다(적용한 것은 건너뛴다): 엔진보다 먼저 떠도 큐 테이블이 있다.
    storage.migrate().await?;
    tracing::info!(world = %config.world_id, tick_ms = config.tick.as_millis(), "scheduler-worker 대기 중");
    let mut ticker = interval(config.tick);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut count: u64 = 0;
    let mut pruned_day = None;
    let stop = shutdown();
    tokio::pin!(stop);
    loop {
        tokio::select! {
            _ = ticker.tick() => {}
            () = &mut stop => return Ok(()),
        }
        count += 1;
        let now_ms = unix_ms();
        if let Err(error) = submit_tick(&storage, &config, now_ms).await {
            tracing::warn!(%error, "명령을 제출하지 못했다");
        }
        if count.is_multiple_of(PURGE_EVERY_TICKS)
            && let Err(error) = storage
                .purge_finished(now_ms.saturating_sub(KEEP_FINISHED_MS))
                .await
        {
            tracing::warn!(%error, "끝난 명령을 지우지 못했다");
        }
        match prune_if_due(&storage, &mut pruned_day, now_ms).await {
            Ok(Some(removed)) => tracing::info!(removed, "만료된 전투 기록을 지웠다"),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, "전투 기록 정리에 실패했다: 다음 간격에 다시 한다")
            }
        }
    }
}

/// 이 구간의 `settle_due` 를 한 번 제출한다. 같은 구간을 다시 제출하면(워커가 둘이거나 재시작) `Duplicate` 다.
///
/// # Errors
/// 큐(DB) 오류.
pub async fn submit_tick(
    queue: &dyn CommandQueue,
    config: &Config,
    now_ms: u64,
) -> Result<Submitted, StorageError> {
    let tick_ms = u64::try_from(config.tick.as_millis())
        .unwrap_or(u64::MAX)
        .max(1);
    queue
        .submit(
            NewCommand {
                world_id: config.world_id.clone(),
                kind: Command::SettleDue.kind().to_owned(),
                payload: serde_json::json!({}),
                idempotency_key: format!("{}:{}", Command::SettleDue.kind(), now_ms / tick_ms),
            },
            now_ms,
        )
        .await
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let terminate = signal::unix::signal(signal::unix::SignalKind::terminate());
        match terminate {
            Ok(mut stream) => {
                tokio::select! {
                    _ = signal::ctrl_c() => {}
                    _ = stream.recv() => {}
                }
            }
            Err(_) => {
                let _ = signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = signal::ctrl_c().await;
    }
}

#[cfg(test)]
mod tests;
