//! 계정·세션 쿼리.

use living_world_domain::ids::AccountId;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::accounts::{NewAccount, NewSession, RecoveryRecord, SessionRecord, TokenHash};
use crate::error::StorageError;

/// 계정 행과 첫 세션을 한 트랜잭션으로 쓴다.
pub(super) async fn create(
    pool: &PgPool,
    new: &NewAccount,
    now_ms: u64,
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    query(
        "INSERT INTO accounts (account_id, recovery_lookup, recovery_hash, created_at_ms) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(&new.id.0)
    .bind(&new.recovery_lookup)
    .bind(&new.recovery_hash)
    .bind(to_db(now_ms)?)
    .execute(&mut *tx)
    .await?;
    insert_session(&mut tx, &new.id, &new.session, now_ms).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn recovery_of(
    pool: &PgPool,
    lookup: &str,
) -> Result<Option<RecoveryRecord>, StorageError> {
    query("SELECT account_id, recovery_hash FROM accounts WHERE recovery_lookup = $1")
        .bind(lookup)
        .fetch_optional(pool)
        .await?
        .map(|row| {
            Ok::<_, StorageError>(RecoveryRecord {
                account: AccountId(row.try_get("account_id")?),
                hash: row.try_get("recovery_hash")?,
            })
        })
        .transpose()
}

/// 만료된 세션 행을 치우고 새 세션을 더한다.
pub(super) async fn open(
    pool: &PgPool,
    account: &AccountId,
    session: &NewSession,
    now_ms: u64,
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    query("DELETE FROM account_sessions WHERE expires_at_ms <= $1")
        .bind(to_db(now_ms)?)
        .execute(&mut *tx)
        .await?;
    insert_session(&mut tx, account, session, now_ms).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn find(
    pool: &PgPool,
    token_hash: &TokenHash,
    now_ms: u64,
) -> Result<Option<SessionRecord>, StorageError> {
    query(
        "SELECT account_id, last_used_ms, expires_at_ms FROM account_sessions \
         WHERE token_hash = $1 AND expires_at_ms > $2",
    )
    .bind(token_hash.as_slice())
    .bind(to_db(now_ms)?)
    .fetch_optional(pool)
    .await?
    .map(|row| {
        Ok(SessionRecord {
            account: AccountId(row.try_get("account_id")?),
            last_used_ms: from_db(row.try_get("last_used_ms")?)?,
            expires_at_ms: from_db(row.try_get("expires_at_ms")?)?,
        })
    })
    .transpose()
}

pub(super) async fn extend(
    pool: &PgPool,
    token_hash: &TokenHash,
    now_ms: u64,
    expires_at_ms: u64,
) -> Result<(), StorageError> {
    query(
        "UPDATE account_sessions SET last_used_ms = $2, expires_at_ms = $3 WHERE token_hash = $1",
    )
    .bind(token_hash.as_slice())
    .bind(to_db(now_ms)?)
    .bind(to_db(expires_at_ms)?)
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn close(pool: &PgPool, token_hash: &TokenHash) -> Result<bool, StorageError> {
    let removed = query("DELETE FROM account_sessions WHERE token_hash = $1")
        .bind(token_hash.as_slice())
        .execute(pool)
        .await?
        .rows_affected();
    Ok(removed == 1)
}

async fn insert_session(
    conn: &mut sqlx::PgConnection,
    account: &AccountId,
    session: &NewSession,
    now_ms: u64,
) -> Result<(), StorageError> {
    query(
        "INSERT INTO account_sessions \
         (token_hash, account_id, created_at_ms, last_used_ms, expires_at_ms) \
         VALUES ($1, $2, $3, $3, $4)",
    )
    .bind(session.token_hash.as_slice())
    .bind(&account.0)
    .bind(to_db(now_ms)?)
    .bind(to_db(session.expires_at_ms)?)
    .execute(conn)
    .await?;
    Ok(())
}
