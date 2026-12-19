//! 관리자 조작 감사 기록 SQL. 쓰기는 조작이 자기 트랜잭션 안에서 `record` 로 하고, 읽기(`page`)만 따로 있다.

use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::AuditEntry;
use crate::ops::AuditQuery;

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

/// 조건에 맞는 감사 기록을 최신 순으로 (`before_id` 가 있으면 그보다 오래된 것만).
pub(super) async fn page(
    pool: &PgPool,
    world_id: &str,
    filter: &AuditQuery,
) -> Result<Vec<AuditEntry>, StorageError> {
    let mut sql = QueryBuilder::<Postgres>::new(
        "SELECT id, at_ms, action, subject, detail FROM admin_audit WHERE world_id = ",
    );
    sql.push_bind(world_id);
    if let Some(before_id) = filter.before_id {
        sql.push(" AND id < ").push_bind(to_db(before_id)?);
    }
    if let Some(action) = &filter.action {
        sql.push(" AND action = ").push_bind(action);
    }
    if let Some(character_id) = filter.character_id {
        let text = character_id.to_string();
        sql.push(" AND (subject = ")
            .push_bind(text.clone())
            .push(" OR detail ->> 'character_id' = ")
            .push_bind(text)
            .push(")");
    }
    if let Some(from_ms) = filter.from_ms {
        sql.push(" AND at_ms >= ").push_bind(to_db(from_ms)?);
    }
    if let Some(to_ms) = filter.to_ms {
        sql.push(" AND at_ms < ").push_bind(to_db(to_ms)?);
    }
    sql.push(" ORDER BY id DESC LIMIT ")
        .push_bind(i64::from(filter.limit));
    sql.build()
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
