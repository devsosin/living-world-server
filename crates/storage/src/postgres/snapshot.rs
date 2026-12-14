//! 스냅샷·예약 작업·배회 개체 상태 쿼리.

use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::{JobRecord, PersistedWorld, RoamerRecord};

pub(super) async fn load(
    pool: &PgPool,
    world_id: &str,
) -> Result<Option<PersistedWorld>, StorageError> {
    let Some(row) = query(
        "SELECT last_seq, state_version, game_time, time_scale, clock_running, saved_at_ms, state \
         FROM world_snapshots WHERE world_id = $1",
    )
    .bind(world_id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let state: Json<serde_json::Value> = row.try_get("state")?;
    let jobs = query(
        "SELECT ordinal, due, kind FROM scheduler_jobs WHERE world_id = $1 ORDER BY due, ordinal",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|job| {
        Ok(JobRecord {
            ordinal: from_db(job.try_get("ordinal")?)?,
            due: from_db(job.try_get("due")?)?,
            kind: job.try_get("kind")?,
        })
    })
    .collect::<Result<Vec<_>, StorageError>>()?;
    let roamers = query(
        "SELECT roamer_id, respawn_at FROM roamer_states WHERE world_id = $1 ORDER BY roamer_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|roamer| {
        let id: i64 = roamer.try_get("roamer_id")?;
        let respawn_at: Option<i64> = roamer.try_get("respawn_at")?;
        Ok(RoamerRecord {
            roamer_id: u32::try_from(id)
                .map_err(|_| StorageError::Corrupt(format!("개체 번호 {id}")))?,
            respawn_at: respawn_at.map(from_db).transpose()?,
        })
    })
    .collect::<Result<Vec<_>, StorageError>>()?;
    Ok(Some(PersistedWorld {
        last_seq: from_db(row.try_get("last_seq")?)?,
        state_version: from_db(row.try_get("state_version")?)?,
        game_time: from_db(row.try_get("game_time")?)?,
        time_scale: row.try_get("time_scale")?,
        clock_running: row.try_get("clock_running")?,
        saved_at_ms: from_db(row.try_get("saved_at_ms")?)?,
        state: state.0,
        jobs,
        roamers,
    }))
}

/// 월드의 저장본을 통째로 바꾼다 (스냅샷 upsert, 작업·개체 상태는 지우고 다시 쓴다).
pub(super) async fn replace(
    conn: &mut PgConnection,
    world_id: &str,
    world: &PersistedWorld,
) -> Result<(), StorageError> {
    query(
        "INSERT INTO world_snapshots \
         (world_id, last_seq, state_version, game_time, time_scale, clock_running, saved_at_ms, state) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (world_id) DO UPDATE SET last_seq = $2, state_version = $3, game_time = $4, \
         time_scale = $5, clock_running = $6, saved_at_ms = $7, state = $8, updated_at = now()",
    )
    .bind(world_id)
    .bind(to_db(world.last_seq)?)
    .bind(to_db(world.state_version)?)
    .bind(to_db(world.game_time)?)
    .bind(world.time_scale)
    .bind(world.clock_running)
    .bind(to_db(world.saved_at_ms)?)
    .bind(Json(&world.state))
    .execute(&mut *conn)
    .await?;
    query("DELETE FROM scheduler_jobs WHERE world_id = $1")
        .bind(world_id)
        .execute(&mut *conn)
        .await?;
    for job in &world.jobs {
        query("INSERT INTO scheduler_jobs (world_id, ordinal, due, kind) VALUES ($1, $2, $3, $4)")
            .bind(world_id)
            .bind(to_db(job.ordinal)?)
            .bind(to_db(job.due)?)
            .bind(&job.kind)
            .execute(&mut *conn)
            .await?;
    }
    query("DELETE FROM roamer_states WHERE world_id = $1")
        .bind(world_id)
        .execute(&mut *conn)
        .await?;
    for roamer in &world.roamers {
        query("INSERT INTO roamer_states (world_id, roamer_id, respawn_at) VALUES ($1, $2, $3)")
            .bind(world_id)
            .bind(i64::from(roamer.roamer_id))
            .bind(roamer.respawn_at.map(to_db).transpose()?)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
