//! 명령 큐 SQL. 집기는 `FOR UPDATE SKIP LOCKED` 한 문장이라 처리자가 여럿이어도 한 행을 한 곳만 집는다.

use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::commands::{ClaimedCommand, CommandState, MAX_ATTEMPTS, NewCommand, Submitted};
use crate::error::StorageError;

pub(super) async fn submit(
    pool: &PgPool,
    command: NewCommand,
    now_ms: u64,
) -> Result<Submitted, StorageError> {
    let inserted = query(
        "INSERT INTO world_commands (world_id, kind, payload, idempotency_key, created_ms) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (world_id, idempotency_key) DO NOTHING RETURNING id",
    )
    .bind(&command.world_id)
    .bind(&command.kind)
    .bind(Json(&command.payload))
    .bind(&command.idempotency_key)
    .bind(to_db(now_ms)?)
    .fetch_optional(pool)
    .await?;
    if let Some(row) = inserted {
        return Ok(Submitted::Queued(from_db(row.try_get("id")?)?));
    }
    let existing =
        query("SELECT id FROM world_commands WHERE world_id = $1 AND idempotency_key = $2")
            .bind(&command.world_id)
            .bind(&command.idempotency_key)
            .fetch_one(pool)
            .await?;
    Ok(Submitted::Duplicate(from_db(existing.try_get("id")?)?))
}

pub(super) async fn claim(
    pool: &PgPool,
    world_id: &str,
    consumer: &str,
    lease_ms: u64,
    now_ms: u64,
) -> Result<Option<ClaimedCommand>, StorageError> {
    let now = to_db(now_ms)?;
    // 시도 횟수를 다 쓴 명령은 집지 않고 끝낸다.
    query(
        "UPDATE world_commands SET status = 'failed', finished_ms = $2, \
         result = $4 \
         WHERE world_id = $1 AND attempts >= $3 \
         AND (status = 'queued' OR (status = 'leased' AND lease_until_ms <= $2))",
    )
    .bind(world_id)
    .bind(now)
    .bind(i32::try_from(MAX_ATTEMPTS).unwrap_or(i32::MAX))
    .bind(Json(
        json!({ "status": "failed", "reason": "attempts_exhausted" }),
    ))
    .execute(pool)
    .await?;
    let row = query(
        "UPDATE world_commands SET status = 'leased', leased_by = $2, lease_until_ms = $3, \
         attempts = attempts + 1 \
         WHERE id = (SELECT id FROM world_commands WHERE world_id = $1 \
           AND (status = 'queued' OR (status = 'leased' AND lease_until_ms <= $4)) \
           ORDER BY id FOR UPDATE SKIP LOCKED LIMIT 1) \
         RETURNING id, kind, payload, idempotency_key, attempts",
    )
    .bind(world_id)
    .bind(consumer)
    .bind(to_db(now_ms.saturating_add(lease_ms))?)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    row.map(|row| {
        let payload: Json<Value> = row.try_get("payload")?;
        let attempts: i32 = row.try_get("attempts")?;
        Ok(ClaimedCommand {
            id: from_db(row.try_get("id")?)?,
            kind: row.try_get("kind")?,
            payload: payload.0,
            idempotency_key: row.try_get("idempotency_key")?,
            attempts: u32::try_from(attempts).unwrap_or(u32::MAX),
        })
    })
    .transpose()
}

pub(super) async fn heartbeat(
    pool: &PgPool,
    id: u64,
    consumer: &str,
    lease_ms: u64,
    now_ms: u64,
) -> Result<bool, StorageError> {
    let done = query(
        "UPDATE world_commands SET lease_until_ms = $3 \
         WHERE id = $1 AND status = 'leased' AND leased_by = $2",
    )
    .bind(to_db(id)?)
    .bind(consumer)
    .bind(to_db(now_ms.saturating_add(lease_ms))?)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn complete(
    pool: &PgPool,
    id: u64,
    consumer: &str,
    failed: bool,
    outcome: Value,
    now_ms: u64,
) -> Result<bool, StorageError> {
    let done = query(
        "UPDATE world_commands SET status = $3, result = $4, finished_ms = $5 \
         WHERE id = $1 AND status = 'leased' AND leased_by = $2",
    )
    .bind(to_db(id)?)
    .bind(consumer)
    .bind(if failed { "failed" } else { "done" })
    .bind(Json(outcome))
    .bind(to_db(now_ms)?)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn state(pool: &PgPool, id: u64) -> Result<Option<CommandState>, StorageError> {
    let row = query("SELECT status FROM world_commands WHERE id = $1")
        .bind(to_db(id)?)
        .fetch_optional(pool)
        .await?;
    row.map(|row| {
        let status: String = row.try_get("status")?;
        CommandState::parse(&status)
            .ok_or_else(|| StorageError::Corrupt(format!("알 수 없는 명령 상태 {status}")))
    })
    .transpose()
}

pub(super) async fn purge_finished(
    pool: &PgPool,
    finished_before_ms: u64,
) -> Result<u64, StorageError> {
    let done = query(
        "DELETE FROM world_commands \
         WHERE status IN ('done', 'failed') AND finished_ms < $1",
    )
    .bind(to_db(finished_before_ms)?)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}
