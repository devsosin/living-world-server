//! 월드 일시정지 상태 SQL: 상태 변경과 감사 기록이 한 트랜잭션이다.

use serde_json::json;
use sqlx::{PgPool, Row, query};

use super::audit;
use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::ops::{PauseState, WORLD_PAUSE_ACTION, WORLD_RESUME_ACTION};

pub(super) async fn state(
    pool: &PgPool,
    world_id: &str,
) -> Result<Option<PauseState>, StorageError> {
    query("SELECT paused, changed_at_ms FROM world_control WHERE world_id = $1")
        .bind(world_id)
        .fetch_optional(pool)
        .await?
        .map(|row| {
            Ok(PauseState {
                paused: row.try_get("paused")?,
                changed_at_ms: from_db(row.try_get("changed_at_ms")?)?,
            })
        })
        .transpose()
}

/// 상태가 바뀌면 갱신과 감사 기록을 함께 쓰고 `true`. 이미 그 상태면 아무것도 쓰지 않는다 (행 잠금이라 동시 호출은 차례로 본다).
pub(super) async fn set_paused(
    pool: &PgPool,
    world_id: &str,
    paused: bool,
    now_ms: u64,
    reason: Option<&str>,
) -> Result<bool, StorageError> {
    let mut tx = pool.begin().await?;
    query(
        "INSERT INTO world_control (world_id, paused, changed_at_ms) VALUES ($1, false, 0) \
         ON CONFLICT (world_id) DO NOTHING",
    )
    .bind(world_id)
    .execute(&mut *tx)
    .await?;
    let current: bool = query("SELECT paused FROM world_control WHERE world_id = $1 FOR UPDATE")
        .bind(world_id)
        .fetch_one(&mut *tx)
        .await?
        .try_get("paused")?;
    if current == paused {
        return Ok(false);
    }
    query("UPDATE world_control SET paused = $2, changed_at_ms = $3 WHERE world_id = $1")
        .bind(world_id)
        .bind(paused)
        .bind(to_db(now_ms)?)
        .execute(&mut *tx)
        .await?;
    let action = if paused {
        WORLD_PAUSE_ACTION
    } else {
        WORLD_RESUME_ACTION
    };
    audit::record(
        &mut tx,
        world_id,
        now_ms,
        action,
        world_id,
        &json!({ "reason": reason }),
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}
