//! 이벤트 로그 쿼리 (추가 전용).

use living_world_protocol::{EventBody, EventSeq, StateVersion, WorldEvent};
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::CharacterEvent;

/// 이벤트를 쓴다. 같은 `(world_id, character_id, seq)` 는 건너뛴다 (커밋 재시도가 중복을 만들지 않는다).
pub(super) async fn insert(
    conn: &mut PgConnection,
    world_id: &str,
    events: &[CharacterEvent],
) -> Result<(), StorageError> {
    for CharacterEvent {
        character_id,
        event,
    } in events
    {
        query(
            "INSERT INTO world_events (world_id, character_id, seq, state_version, text, body) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (world_id, character_id, seq) DO NOTHING",
        )
        .bind(world_id)
        .bind(to_db(*character_id)?)
        .bind(to_db(event.seq.0)?)
        .bind(to_db(event.state_version.0)?)
        .bind(&event.text)
        .bind(Json(&event.body))
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub(super) async fn after(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
    after: EventSeq,
    limit: u32,
) -> Result<Vec<WorldEvent>, StorageError> {
    let rows = query(
        "SELECT seq, state_version, text, body FROM world_events \
         WHERE world_id = $1 AND character_id = $2 AND seq > $3 ORDER BY seq LIMIT $4",
    )
    .bind(world_id)
    .bind(to_db(character_id)?)
    .bind(to_db(after.0)?)
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?;
    rows.iter().map(event).collect()
}

/// 가장 최근 `limit` 개를 오래된 것부터.
pub(super) async fn recent(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
    limit: u32,
) -> Result<Vec<WorldEvent>, StorageError> {
    let rows = query(
        "SELECT seq, state_version, text, body FROM world_events \
         WHERE world_id = $1 AND character_id = $2 ORDER BY seq DESC LIMIT $3",
    )
    .bind(world_id)
    .bind(to_db(character_id)?)
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?;
    let mut events = rows.iter().map(event).collect::<Result<Vec<_>, _>>()?;
    events.reverse();
    Ok(events)
}

fn event(row: &PgRow) -> Result<WorldEvent, StorageError> {
    let body: Json<EventBody> = row.try_get("body")?;
    Ok(WorldEvent {
        seq: EventSeq(from_db(row.try_get("seq")?)?),
        state_version: StateVersion(from_db(row.try_get("state_version")?)?),
        text: row.try_get("text")?,
        staging: None,
        body: body.0,
    })
}
