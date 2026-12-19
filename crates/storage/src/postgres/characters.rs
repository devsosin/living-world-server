//! 캐릭터 개인 상태 문서와 소유 장부 쿼리.

use living_world_domain::ids::AccountId;
use serde_json::json;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool, Row, query};

use super::audit;
use super::numbers::{from_db, to_db};
use crate::error::StorageError;
use crate::model::{AssignOutcome, CLAIM_ACTION, CharacterOwnership, CharacterRecord};

/// 월드의 캐릭터 상태 문서 (캐릭터 번호 순).
pub(super) async fn load(
    pool: &PgPool,
    world_id: &str,
) -> Result<Vec<CharacterRecord>, StorageError> {
    query(
        "SELECT character_id, doc FROM world_characters WHERE world_id = $1 ORDER BY character_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        let doc: Json<serde_json::Value> = row.try_get("doc")?;
        Ok(CharacterRecord {
            character_id: from_db(row.try_get("character_id")?)?,
            doc: doc.0,
            owner: None,
        })
    })
    .collect()
}

/// 상태 문서를 쓴다 (없으면 `owner` 와 함께 새로 만들고, 있으면 문서만 바꾼다: 소유 열은 건드리지 않는다).
/// 목록에 없는 캐릭터는 지우지 않는다.
pub(super) async fn upsert(
    conn: &mut PgConnection,
    world_id: &str,
    characters: &[CharacterRecord],
) -> Result<(), StorageError> {
    for record in characters {
        query(
            "INSERT INTO world_characters (world_id, character_id, doc, owner_account_id) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (world_id, character_id) DO UPDATE SET doc = $3, updated_at = now()",
        )
        .bind(world_id)
        .bind(to_db(record.character_id)?)
        .bind(Json(&record.doc))
        .bind(record.owner.as_ref().map(|owner| owner.0.as_str()))
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub(super) async fn ownership(
    pool: &PgPool,
    world_id: &str,
) -> Result<Vec<CharacterOwnership>, StorageError> {
    query(
        "SELECT character_id, owner_account_id FROM world_characters \
         WHERE world_id = $1 ORDER BY character_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        let owner: Option<String> = row.try_get("owner_account_id")?;
        Ok(CharacterOwnership {
            character_id: from_db(row.try_get("character_id")?)?,
            owner: owner.map(AccountId),
        })
    })
    .collect()
}

pub(super) async fn owned_by(
    pool: &PgPool,
    world_id: &str,
    owner: &AccountId,
) -> Result<Vec<u64>, StorageError> {
    query(
        "SELECT character_id FROM world_characters \
         WHERE world_id = $1 AND owner_account_id = $2 ORDER BY character_id",
    )
    .bind(world_id)
    .bind(&owner.0)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| from_db(row.try_get("character_id")?))
    .collect()
}

/// 소유 없는 캐릭터만 묶는다 (한 문장으로 조건을 걸어 두 요청이 겹쳐도 먼저 온 쪽만 이긴다).
pub(super) async fn assign_owner(
    conn: &mut PgConnection,
    world_id: &str,
    character_id: u64,
    owner: &AccountId,
) -> Result<AssignOutcome, StorageError> {
    let id = to_db(character_id)?;
    let updated = query(
        "UPDATE world_characters SET owner_account_id = $3, updated_at = now() \
         WHERE world_id = $1 AND character_id = $2 AND owner_account_id IS NULL",
    )
    .bind(world_id)
    .bind(id)
    .bind(&owner.0)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if updated == 1 {
        return Ok(AssignOutcome::Assigned);
    }
    let current: Option<Option<String>> = query(
        "SELECT owner_account_id FROM world_characters WHERE world_id = $1 AND character_id = $2",
    )
    .bind(world_id)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|row| row.try_get("owner_account_id"))
    .transpose()?;
    Ok(match current {
        None => AssignOutcome::NoSuchCharacter,
        Some(Some(existing)) if existing == owner.0 => AssignOutcome::AlreadyOwned,
        Some(_) => AssignOutcome::OwnedByOther,
    })
}

/// 관리자 claim: 묶기 시도와 감사 기록을 한 트랜잭션으로 쓴다 (거절도 기록한다).
pub(super) async fn claim(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
    owner: &AccountId,
    now_ms: u64,
) -> Result<AssignOutcome, StorageError> {
    let mut tx = pool.begin().await?;
    let outcome = assign_owner(&mut tx, world_id, character_id, owner).await?;
    audit::record(
        &mut tx,
        world_id,
        now_ms,
        CLAIM_ACTION,
        &owner.0,
        &json!({ "character_id": character_id, "outcome": outcome.as_str() }),
    )
    .await?;
    tx.commit().await?;
    Ok(outcome)
}
