//! 전투 기록 (SRV-151, design/31): 틱마다 컴팩트 델타를 쌓고(`recorder`), 끝나면 압축해 저장한다(`save`).
//! 시드·명령 로그는 서버 전용 칸에만 두고(`codec::SeedLog`), 다시 돌려 검증한다(`verify`).

mod codec;
mod constants;
mod recorder;
mod save;
mod verify;

use living_world_storage::BattleRecordStore;

use crate::clock::Clock;

pub use codec::{SeedLog, decode_replay, decode_seed_log, encode_replay, encode_seed_log};
pub use constants::{
    DAY_MS, DEFAULT_LIST_LIMIT, MAX_LIST_LIMIT, PRUNE_INTERVAL_SECONDS, RETAIN_DAYS,
};
pub use recorder::Recorder;
pub use save::{Finished, save};
pub use verify::{Verdict, VerifyError, verify};

/// 보관 기간(90일)이 지난 기록을 지운다 (일일 정리). 지운 수.
pub async fn prune_expired(
    records: &dyn living_world_storage::BattleRecordStore,
    now_ms: i64,
) -> Result<u64, living_world_storage::StorageError> {
    records
        .prune_battle_records(now_ms - RETAIN_DAYS as i64 * DAY_MS)
        .await
}

/// 하루에 한 번 보관 기간이 지난 기록을 지운다 (tokio 런타임 안에서 부른다).
/// 설계는 `scheduler-worker` 의 일일 작업이지만 그 앱에는 아직 저장소 연결이 없어 엔진이 맡는다 (follow-up 이슈).
pub fn spawn_pruner(
    records: std::sync::Arc<dyn BattleRecordStore>,
    clock: std::sync::Arc<dyn Clock>,
) {
    tokio::spawn(async move {
        let mut daily =
            tokio::time::interval(std::time::Duration::from_secs(PRUNE_INTERVAL_SECONDS));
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
