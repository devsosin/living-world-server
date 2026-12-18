//! 관리자 조작 감사 기록 SQL. 쓰기는 조작이 자기 트랜잭션 안에서 `record` 로 하고, 읽기만 따로 있다.

use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::AuditEntry;

/// 한 줄을 더한다 (호출한 조작의 트랜잭션 안에서).
pub(super) async fn record(
    conn: &mut PgConnection,
    world_id: &str,
    now_ms: u64,
    action: &str,
    subject: &str,
    detail: &Value,
) -> Result<(), StorageError> {
    query(
        "INSERT INTO admin_audit (world_id, at_ms, action, subject, detail) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(world_id)
    .bind(to_db(now_ms)?)
    .bind(action)
    .bind(subject)
    .bind(Json(detail))
    .execute(conn)
    .await?;
    Ok(())
}

pub(super) async fn latest(
    pool: &PgPool,
    world_id: &str,
    limit: u32,
) -> Result<Vec<AuditEntry>, StorageError> {
    query(
        "SELECT id, at_ms, action, subject, detail FROM admin_audit \
         WHERE world_id = $1 ORDER BY id DESC LIMIT $2",
    )
    .bind(world_id)
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        let detail: Json<Value> = row.try_get("detail")?;
        Ok(AuditEntry {
            id: from_db(row.try_get("id")?)?,
            at_ms: from_db(row.try_get("at_ms")?)?,
            action: row.try_get("action")?,
            subject: row.try_get("subject")?,
            detail: detail.0,
        })
    })
    .collect()
}
