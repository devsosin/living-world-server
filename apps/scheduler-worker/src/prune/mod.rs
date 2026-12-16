//! 전투 기록 일일 정리 (design/31, SRV-151 후속): 보관 기간이 지난 기록을 하루에 한 번 지운다.
//! DELETE 는 멱등이라 워커가 여러 개 떠도 해롭지 않다 (같은 기록은 한 번만 지워지고 나머지는 0건).

use living_world_storage::{BattleRecordStore, StorageError};

/// 기록을 보관하는 기간 (실시간 일, 가설).
pub const RETAIN_DAYS: i64 = 90;

/// 하루의 밀리초.
const DAY_MS: u64 = 86_400_000;

/// 오늘(UTC 날짜 번호)의 정리를 아직 안 했으면 한 번 한다. 지운 수 (이미 했으면 `None`).
/// 실패하면 `last_day` 를 바꾸지 않아 다음 간격에 다시 시도한다.
///
/// # Errors
/// 저장소 오류.
pub async fn prune_if_due(
    records: &dyn BattleRecordStore,
    last_day: &mut Option<u64>,
    now_ms: u64,
) -> Result<Option<u64>, StorageError> {
    let day = now_ms / DAY_MS;
    if *last_day == Some(day) {
        return Ok(None);
    }
    let now = i64::try_from(now_ms).unwrap_or(i64::MAX);
    let removed = records
        .prune_battle_records(now.saturating_sub(RETAIN_DAYS * DAY_MS as i64))
        .await?;
    *last_day = Some(day);
    Ok(Some(removed))
}

#[cfg(test)]
mod tests;
