//! 전투 기록 쿼리 (SRV-151): 쓰기 + 보관 정리는 한 트랜잭션.

use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::{BattleRecord, BattleRecordMeta, RetentionLimits};

/// 메타데이터 열 목록 (리터럴이어야 쿼리 문자열에 이어 붙일 수 있다).
macro_rules! meta_columns {
    () => {
        "battle_id, character_id, ended_at_ms, rule_version, protocol_version, format_version, \
         units, ticks, result, summary, highlight, place, size_bytes"
    };
}

pub(super) async fn save(
    pool: &PgPool,
    world_id: &str,
    record: &BattleRecord,
    limits: RetentionLimits,
) -> Result<u32, StorageError> {
    let meta = &record.meta;
    let mut tx = pool.begin().await?;
    query(
        "INSERT INTO battle_records (world_id, battle_id, character_id, ended_at_ms, rule_version, \
         protocol_version, format_version, units, ticks, result, summary, highlight, place, \
         size_bytes, payload, seed_log) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16) \
         ON CONFLICT (world_id, battle_id) DO UPDATE SET \
           character_id = EXCLUDED.character_id, ended_at_ms = EXCLUDED.ended_at_ms, \
           rule_version = EXCLUDED.rule_version, protocol_version = EXCLUDED.protocol_version, \
           format_version = EXCLUDED.format_version, units = EXCLUDED.units, ticks = EXCLUDED.ticks, \
           result = EXCLUDED.result, summary = EXCLUDED.summary, highlight = EXCLUDED.highlight, \
           place = EXCLUDED.place, size_bytes = EXCLUDED.size_bytes, payload = EXCLUDED.payload, \
           seed_log = EXCLUDED.seed_log",
    )
    .bind(world_id)
    .bind(to_db(meta.battle_id)?)
    .bind(to_db(meta.character_id)?)
    .bind(meta.ended_at_ms)
    .bind(to_i32(meta.rule_version)?)
    .bind(to_i32(meta.protocol_version)?)
    .bind(to_i32(meta.format_version)?)
    .bind(to_i32(meta.units)?)
    .bind(to_i32(meta.ticks)?)
    .bind(Json(&meta.result))
    .bind(&meta.summary)
    .bind(meta.highlight)
    .bind(meta.place.as_ref().map(Json))
    .bind(to_db(record.payload.len() as u64)?)
    .bind(&record.payload)
    .bind(&record.seed_log)
    .execute(&mut *tx)
    .await?;
    let mut removed = 0u64;
    for (highlight, keep) in [(false, limits.normal), (true, limits.protected)] {
        // 최신 `keep` 건(전투 ID 큰 순)을 남기고 나머지를 지운다.
        let result = query(
            "DELETE FROM battle_records WHERE world_id = $1 AND character_id = $2 AND highlight = $3 \
             AND battle_id NOT IN (SELECT battle_id FROM battle_records \
               WHERE world_id = $1 AND character_id = $2 AND highlight = $3 \
               ORDER BY battle_id DESC LIMIT $4)",
        )
        .bind(world_id)
        .bind(to_db(meta.character_id)?)
        .bind(highlight)
        .bind(i64::from(keep))
        .execute(&mut *tx)
        .await?;
        removed += result.rows_affected();
    }
    tx.commit().await?;
    Ok(removed as u32)
}

pub(super) async fn list(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
    before: Option<u64>,
    limit: u32,
) -> Result<Vec<BattleRecordMeta>, StorageError> {
    let before = before.map_or(Ok(i64::MAX), to_db)?;
    let rows = query(concat!(
        "SELECT ",
        meta_columns!(),
        " FROM battle_records WHERE world_id = $1 AND character_id = $2 AND battle_id < $3 \
         ORDER BY battle_id DESC LIMIT $4"
    ))
    .bind(world_id)
    .bind(to_db(character_id)?)
    .bind(before)
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?;
    rows.iter().map(meta_from_row).collect()
}

pub(super) async fn get(
    pool: &PgPool,
    world_id: &str,
    battle_id: u64,
) -> Result<Option<(BattleRecordMeta, Vec<u8>)>, StorageError> {
    let row = query(concat!(
        "SELECT ",
        meta_columns!(),
        ", payload FROM battle_records WHERE world_id = $1 AND battle_id = $2"
    ))
    .bind(world_id)
    .bind(to_db(battle_id)?)
    .fetch_optional(pool)
    .await?;
    row.map(|row| Ok((meta_from_row(&row)?, row.try_get("payload")?)))
        .transpose()
}

pub(super) async fn seed_log(
    pool: &PgPool,
    world_id: &str,
    battle_id: u64,
) -> Result<Option<Vec<u8>>, StorageError> {
    let row = query("SELECT seed_log FROM battle_records WHERE world_id = $1 AND battle_id = $2")
        .bind(world_id)
        .bind(to_db(battle_id)?)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|row| row.try_get("seed_log")).transpose()?)
}

pub(super) async fn prune(pool: &PgPool, cutoff_ms: i64) -> Result<u64, StorageError> {
    let result = query("DELETE FROM battle_records WHERE ended_at_ms < $1")
        .bind(cutoff_ms)
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_character(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
) -> Result<u64, StorageError> {
    let result = query("DELETE FROM battle_records WHERE world_id = $1 AND character_id = $2")
        .bind(world_id)
        .bind(to_db(character_id)?)
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}

fn meta_from_row(row: &PgRow) -> Result<BattleRecordMeta, StorageError> {
    let result: Json<Value> = row.try_get("result")?;
    let place: Option<Json<Value>> = row.try_get("place")?;
    Ok(BattleRecordMeta {
        battle_id: from_db(row.try_get("battle_id")?)?,
        character_id: from_db(row.try_get("character_id")?)?,
        ended_at_ms: row.try_get("ended_at_ms")?,
        rule_version: from_i32(row.try_get("rule_version")?)?,
        protocol_version: from_i32(row.try_get("protocol_version")?)?,
        format_version: from_i32(row.try_get("format_version")?)?,
        units: from_i32(row.try_get("units")?)?,
        ticks: from_i32(row.try_get("ticks")?)?,
        result: result.0,
        summary: row.try_get("summary")?,
        highlight: row.try_get("highlight")?,
        place: place.map(|place| place.0),
        size_bytes: from_db(row.try_get("size_bytes")?)?,
    })
}

fn to_i32(value: u32) -> Result<i32, StorageError> {
    i32::try_from(value).map_err(|_| StorageError::Corrupt(format!("{value} 는 integer 를 넘는다")))
}

fn from_i32(value: i32) -> Result<u32, StorageError> {
    u32::try_from(value).map_err(|_| StorageError::Corrupt(format!("음수 값 {value}")))
}
