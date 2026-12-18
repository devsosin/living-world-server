//! 검토 큐 SQL. 전이는 한 트랜잭션에서 행을 잠그고(`FOR UPDATE`) 상태를 확인한 뒤 바꾸고 감사 기록을 쓴다.

use living_world_protocol::{ReviewAction, ReviewStatus};
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::review::{
    NewReview, ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewSubmitted, ReviewTransition,
};

pub(super) async fn submit(
    pool: &PgPool,
    review: NewReview,
    now_ms: u64,
) -> Result<ReviewSubmitted, StorageError> {
    let now = to_db(now_ms)?;
    let mut tx = pool.begin().await?;
    let inserted = query(
        "INSERT INTO review_proposals (world_id, proposal_id, layer, payload, created_ms) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (world_id, proposal_id) DO NOTHING RETURNING id",
    )
    .bind(&review.world_id)
    .bind(&review.proposal_id)
    .bind(&review.layer)
    .bind(Json(&review.payload))
    .bind(now)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = inserted else {
        let existing =
            query("SELECT id FROM review_proposals WHERE world_id = $1 AND proposal_id = $2")
                .bind(&review.world_id)
                .bind(&review.proposal_id)
                .fetch_one(&mut *tx)
                .await?;
        return Ok(ReviewSubmitted::Duplicate(from_db(
            existing.try_get("id")?,
        )?));
    };
    let id: i64 = row.try_get("id")?;
    insert_audit(
        &mut tx,
        id,
        now,
        ReviewAction::Submitted,
        None,
        Some(&review.payload),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ReviewSubmitted::Queued(from_db(id)?))
}

pub(super) async fn list(
    pool: &PgPool,
    world_id: &str,
    status: Option<ReviewStatus>,
    limit: u32,
) -> Result<Vec<ReviewRecord>, StorageError> {
    let rows = query(
        "SELECT id, proposal_id, layer, payload, status, created_ms, decided_ms, note \
         FROM review_proposals \
         WHERE world_id = $1 AND ($2::text IS NULL OR status = $2) ORDER BY id LIMIT $3",
    )
    .bind(world_id)
    .bind(status.map(ReviewStatus::as_str))
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?;
    rows.iter().map(record).collect()
}

pub(super) async fn get(
    pool: &PgPool,
    world_id: &str,
    id: u64,
) -> Result<Option<ReviewRecord>, StorageError> {
    let row = query(
        "SELECT id, proposal_id, layer, payload, status, created_ms, decided_ms, note \
         FROM review_proposals WHERE world_id = $1 AND id = $2",
    )
    .bind(world_id)
    .bind(to_db(id)?)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(record).transpose()
}

pub(super) async fn audit(
    pool: &PgPool,
    world_id: &str,
    id: u64,
) -> Result<Vec<ReviewAuditRecord>, StorageError> {
    let rows = query(
        "SELECT a.action, a.at_ms, a.payload_before, a.payload_after, a.note \
         FROM review_proposal_audit a JOIN review_proposals p ON p.id = a.review_id \
         WHERE p.world_id = $1 AND p.id = $2 ORDER BY a.id",
    )
    .bind(world_id)
    .bind(to_db(id)?)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            let action: String = row.try_get("action")?;
            let before: Option<Json<Value>> = row.try_get("payload_before")?;
            let after: Option<Json<Value>> = row.try_get("payload_after")?;
            Ok(ReviewAuditRecord {
                action: ReviewAction::parse(&action)
                    .ok_or_else(|| StorageError::Corrupt(format!("모르는 감사 행동 {action}")))?,
                at_ms: from_db(row.try_get("at_ms")?)?,
                before: before.map(|json| json.0),
                after: after.map(|json| json.0),
                note: row.try_get("note")?,
            })
        })
        .collect()
}

pub(super) async fn transition(
    pool: &PgPool,
    world_id: &str,
    id: u64,
    transition: ReviewTransition,
    now_ms: u64,
) -> Result<ReviewChange, StorageError> {
    let now = to_db(now_ms)?;
    let id = to_db(id)?;
    let mut tx = pool.begin().await?;
    let Some(row) = query(
        "SELECT id, proposal_id, layer, payload, status, created_ms, decided_ms, note \
         FROM review_proposals WHERE world_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(world_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(ReviewChange::Missing);
    };
    let current = record(&row)?;
    if current.status != transition.from {
        return Ok(ReviewChange::WrongStatus(current.status));
    }
    let payload = transition.payload.as_ref().unwrap_or(&current.payload);
    let updated = query(
        "UPDATE review_proposals SET status = $2, payload = $3, decided_ms = $4, note = $5 \
         WHERE id = $1 \
         RETURNING id, proposal_id, layer, payload, status, created_ms, decided_ms, note",
    )
    .bind(id)
    .bind(transition.to.as_str())
    .bind(Json(payload))
    .bind(now)
    .bind(&transition.note)
    .fetch_one(&mut *tx)
    .await?;
    let before = transition.payload.as_ref().map(|_| &current.payload);
    insert_audit(
        &mut tx,
        id,
        now,
        transition.action,
        before,
        transition.payload.as_ref(),
        transition.note.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(ReviewChange::Changed(record(&updated)?))
}

async fn insert_audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    review_id: i64,
    at_ms: i64,
    action: ReviewAction,
    before: Option<&Value>,
    after: Option<&Value>,
    note: Option<&str>,
) -> Result<(), StorageError> {
    query(
        "INSERT INTO review_proposal_audit (review_id, at_ms, action, payload_before, payload_after, note) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(review_id)
    .bind(at_ms)
    .bind(action.as_str())
    .bind(before.map(Json))
    .bind(after.map(Json))
    .bind(note)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn record(row: &PgRow) -> Result<ReviewRecord, StorageError> {
    let status: String = row.try_get("status")?;
    let payload: Json<Value> = row.try_get("payload")?;
    let decided: Option<i64> = row.try_get("decided_ms")?;
    Ok(ReviewRecord {
        id: from_db(row.try_get("id")?)?,
        proposal_id: row.try_get("proposal_id")?,
        layer: row.try_get("layer")?,
        payload: payload.0,
        status: ReviewStatus::parse(&status)
            .ok_or_else(|| StorageError::Corrupt(format!("모르는 검토 상태 {status}")))?,
        created_ms: from_db(row.try_get("created_ms")?)?,
        decided_ms: decided.map(from_db).transpose()?,
        note: row.try_get("note")?,
    })
}
