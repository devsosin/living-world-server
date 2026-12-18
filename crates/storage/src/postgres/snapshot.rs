//! 스냅샷·예약 작업·배회 개체 상태 쿼리.

use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::{DocRecord, JobRecord, PersistedWorld, RoamerRecord};

const FACTIONS: DocTable = DocTable {
    select: "SELECT faction_id AS key, tag, doc FROM world_factions WHERE world_id = $1 ORDER BY ordinal",
    delete: "DELETE FROM world_factions WHERE world_id = $1",
    insert: "INSERT INTO world_factions (world_id, faction_id, ordinal, doc, tag) VALUES ($1, $2, $3, $4, $5)",
};

const TERRITORIES: DocTable = DocTable {
    select: "SELECT region_id AS key, tag, doc FROM world_territories WHERE world_id = $1 ORDER BY ordinal",
    delete: "DELETE FROM world_territories WHERE world_id = $1",
    insert: "INSERT INTO world_territories (world_id, region_id, ordinal, doc, tag) VALUES ($1, $2, $3, $4, $5)",
};

const INCIDENTS: DocTable = DocTable {
    select: "SELECT event_id AS key, tag, doc FROM world_incidents WHERE world_id = $1 ORDER BY ordinal",
    delete: "DELETE FROM world_incidents WHERE world_id = $1",
    insert: "INSERT INTO world_incidents (world_id, event_id, ordinal, doc, tag) VALUES ($1, $2, $3, $4, $5)",
};

/// 상태 문서 표 하나의 문장 (세 표가 같은 모양이라 키 열 이름만 다르다).
struct DocTable {
    select: &'static str,
    delete: &'static str,
    insert: &'static str,
}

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
        "SELECT ordinal, due, kind, owner_character_id FROM scheduler_jobs WHERE world_id = $1 ORDER BY due, ordinal",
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
            owner: job
                .try_get::<Option<i64>, _>("owner_character_id")?
                .map(from_db)
                .transpose()?,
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
        factions: load_docs(pool, world_id, &FACTIONS).await?,
        territories: load_docs(pool, world_id, &TERRITORIES).await?,
        incidents: load_docs(pool, world_id, &INCIDENTS).await?,
        characters: super::characters::load(pool, world_id).await?,
    }))
}

/// 상태 문서 표 하나를 `ordinal` 순서대로 읽는다.
async fn load_docs(
    pool: &PgPool,
    world_id: &str,
    table: &DocTable,
) -> Result<Vec<DocRecord>, StorageError> {
    query(table.select)
        .bind(world_id)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| {
            let doc: Json<serde_json::Value> = row.try_get("doc")?;
            Ok(DocRecord {
                key: row.try_get("key")?,
                tag: row.try_get("tag")?,
                doc: doc.0,
            })
        })
        .collect()
}

/// 상태 문서 표 하나를 지우고 다시 쓴다.
async fn replace_docs(
    conn: &mut PgConnection,
    world_id: &str,
    table: &DocTable,
    docs: &[DocRecord],
) -> Result<(), StorageError> {
    query(table.delete)
        .bind(world_id)
        .execute(&mut *conn)
        .await?;
    for (ordinal, record) in docs.iter().enumerate() {
        query(table.insert)
            .bind(world_id)
            .bind(&record.key)
            .bind(to_db(ordinal as u64)?)
            .bind(Json(&record.doc))
            .bind(&record.tag)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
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
        query(
            "INSERT INTO scheduler_jobs (world_id, ordinal, due, kind, owner_character_id) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(world_id)
        .bind(to_db(job.ordinal)?)
        .bind(to_db(job.due)?)
        .bind(&job.kind)
        .bind(job.owner.map(to_db).transpose()?)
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
    replace_docs(conn, world_id, &FACTIONS, &world.factions).await?;
    replace_docs(conn, world_id, &TERRITORIES, &world.territories).await?;
    replace_docs(conn, world_id, &INCIDENTS, &world.incidents).await?;
    Ok(())
}
