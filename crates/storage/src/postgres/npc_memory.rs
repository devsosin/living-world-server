//! NPC 기억 쿼리 (SRV-349).

use sqlx::{PgPool, Row, query};

use crate::error::StorageError;
use crate::model::NpcMemoryRecord;

pub(super) async fn save(
    pool: &PgPool,
    world_id: &str,
    records: &[NpcMemoryRecord],
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    for record in records {
        query(
            "INSERT INTO ai_npc_memory (world_id, npc_id, talks, notes, counted) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (world_id, npc_id) DO UPDATE SET \
               talks = EXCLUDED.talks, notes = EXCLUDED.notes, counted = EXCLUDED.counted",
        )
        .bind(world_id)
        .bind(&record.npc_id)
        .bind(i64::from(record.talks))
        .bind(serde_json::json!(record.notes))
        .bind(&record.counted)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn load(
    pool: &PgPool,
    world_id: &str,
) -> Result<Vec<NpcMemoryRecord>, StorageError> {
    let rows = query(
        "SELECT npc_id, talks, notes, counted FROM ai_npc_memory WHERE world_id = $1 ORDER BY npc_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            let talks: i64 = row.try_get("talks")?;
            let notes: serde_json::Value = row.try_get("notes")?;
            Ok(NpcMemoryRecord {
                npc_id: row.try_get("npc_id")?,
                talks: u32::try_from(talks).map_err(|e| StorageError::Corrupt(e.to_string()))?,
                notes: serde_json::from_value(notes)
                    .map_err(|e| StorageError::Corrupt(e.to_string()))?,
                counted: row.try_get("counted")?,
            })
        })
        .collect()
}
