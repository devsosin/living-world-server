//! ai-worker 상태 보고 쿼리 (SRV-345).

use living_world_protocol::AiStatus;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;

pub(super) async fn put(
    pool: &PgPool,
    world_id: &str,
    at_ms: u64,
    status: &AiStatus,
) -> Result<(), StorageError> {
    let json = serde_json::to_value(status).map_err(|e| StorageError::Corrupt(e.to_string()))?;
    query(
        "INSERT INTO ai_worker_status (world_id, updated_at_ms, status) VALUES ($1, $2, $3) \
         ON CONFLICT (world_id) DO UPDATE SET updated_at_ms = EXCLUDED.updated_at_ms, status = EXCLUDED.status",
    )
    .bind(world_id)
    .bind(to_db(at_ms)?)
    .bind(json)
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn get(
    pool: &PgPool,
    world_id: &str,
) -> Result<Option<(u64, AiStatus)>, StorageError> {
    let Some(row) = query("SELECT updated_at_ms, status FROM ai_worker_status WHERE world_id = $1")
        .bind(world_id)
        .fetch_optional(pool)
        .await?
    else {
        return Ok(None);
    };
    let at = from_db(row.try_get("updated_at_ms")?)?;
    let json: serde_json::Value = row.try_get("status")?;
    let status = serde_json::from_value(json).map_err(|e| StorageError::Corrupt(e.to_string()))?;
    Ok(Some((at, status)))
}
