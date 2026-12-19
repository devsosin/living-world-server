//! 채팅 차단·신고·음소거 SQL. 음소거 설정·해제는 감사 기록과 한 트랜잭션이다.

use living_world_domain::ids::AccountId;
use serde_json::json;
use sqlx::{PgPool, Row, query};

use super::audit;
use super::numbers::{from_db, to_db};
use crate::chat::{
    CHAT_MUTE_ACTION, CHAT_UNMUTE_ACTION, ChatBlock, ChatMute, ChatReport, MuteKind, NewChatReport,
};
use crate::error::StorageError;

pub(super) async fn blocks(pool: &PgPool, world_id: &str) -> Result<Vec<ChatBlock>, StorageError> {
    query(
        "SELECT account_id, blocked_character_id FROM chat_blocks \
         WHERE world_id = $1 ORDER BY account_id, blocked_character_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        Ok(ChatBlock {
            account: AccountId(row.try_get("account_id")?),
            blocked: from_db(row.try_get("blocked_character_id")?)?,
        })
    })
    .collect()
}

pub(super) async fn add_block(
    pool: &PgPool,
    world_id: &str,
    account: &AccountId,
    blocked: u64,
    now_ms: u64,
) -> Result<bool, StorageError> {
    let added = query(
        "INSERT INTO chat_blocks (world_id, account_id, blocked_character_id, at_ms) \
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(world_id)
    .bind(&account.0)
    .bind(to_db(blocked)?)
    .bind(to_db(now_ms)?)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(added == 1)
}

pub(super) async fn remove_block(
    pool: &PgPool,
    world_id: &str,
    account: &AccountId,
    blocked: u64,
) -> Result<bool, StorageError> {
    let removed = query(
        "DELETE FROM chat_blocks \
         WHERE world_id = $1 AND account_id = $2 AND blocked_character_id = $3",
    )
    .bind(world_id)
    .bind(&account.0)
    .bind(to_db(blocked)?)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(removed == 1)
}

/// 같은 신고자가 같은 글을 되풀이하면 처음 신고의 번호를 돌려준다.
pub(super) async fn add_report(
    pool: &PgPool,
    world_id: &str,
    report: &NewChatReport,
    now_ms: u64,
) -> Result<u64, StorageError> {
    let inserted = query(
        "INSERT INTO chat_reports (world_id, at_ms, reporter_account, reporter_character, \
         target_character, channel, message_id, message_text, message_at_ms, reason) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
         ON CONFLICT (world_id, reporter_character, message_id) DO NOTHING RETURNING id",
    )
    .bind(world_id)
    .bind(to_db(now_ms)?)
    .bind(report.reporter_account.as_ref().map(|account| &account.0))
    .bind(to_db(report.reporter_character)?)
    .bind(to_db(report.target_character)?)
    .bind(&report.channel)
    .bind(to_db(report.message_id)?)
    .bind(&report.message_text)
    .bind(to_db(report.message_at_ms)?)
    .bind(&report.reason)
    .fetch_optional(pool)
    .await?;
    if let Some(row) = inserted {
        return from_db(row.try_get("id")?);
    }
    let existing = query(
        "SELECT id FROM chat_reports \
         WHERE world_id = $1 AND reporter_character = $2 AND message_id = $3",
    )
    .bind(world_id)
    .bind(to_db(report.reporter_character)?)
    .bind(to_db(report.message_id)?)
    .fetch_one(pool)
    .await?;
    from_db(existing.try_get("id")?)
}

pub(super) async fn reports(
    pool: &PgPool,
    world_id: &str,
    limit: u32,
) -> Result<Vec<ChatReport>, StorageError> {
    query(
        "SELECT id, at_ms, reporter_account, reporter_character, target_character, channel, \
         message_id, message_text, message_at_ms, reason FROM chat_reports \
         WHERE world_id = $1 ORDER BY id DESC LIMIT $2",
    )
    .bind(world_id)
    .bind(i64::from(limit))
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        let account: Option<String> = row.try_get("reporter_account")?;
        Ok(ChatReport {
            id: from_db(row.try_get("id")?)?,
            at_ms: from_db(row.try_get("at_ms")?)?,
            report: NewChatReport {
                reporter_account: account.map(AccountId),
                reporter_character: from_db(row.try_get("reporter_character")?)?,
                target_character: from_db(row.try_get("target_character")?)?,
                channel: row.try_get("channel")?,
                message_id: from_db(row.try_get("message_id")?)?,
                message_text: row.try_get("message_text")?,
                message_at_ms: from_db(row.try_get("message_at_ms")?)?,
                reason: row.try_get("reason")?,
            },
        })
    })
    .collect()
}

pub(super) async fn mutes(pool: &PgPool, world_id: &str) -> Result<Vec<ChatMute>, StorageError> {
    query(
        "SELECT character_id, kind, reason, since_ms, until_ms FROM chat_mutes \
         WHERE world_id = $1 ORDER BY character_id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        let kind: String = row.try_get("kind")?;
        let until: Option<i64> = row.try_get("until_ms")?;
        Ok(ChatMute {
            character_id: from_db(row.try_get("character_id")?)?,
            kind: MuteKind::parse(&kind)
                .ok_or_else(|| StorageError::Corrupt(format!("모르는 음소거 종류 {kind}")))?,
            reason: row.try_get("reason")?,
            since_ms: from_db(row.try_get("since_ms")?)?,
            until_ms: until.map(from_db).transpose()?,
        })
    })
    .collect()
}

pub(super) async fn set_mute(
    pool: &PgPool,
    world_id: &str,
    mute: &ChatMute,
    now_ms: u64,
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    query(
        "INSERT INTO chat_mutes (world_id, character_id, kind, reason, since_ms, until_ms) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         ON CONFLICT (world_id, character_id) DO UPDATE \
         SET kind = $3, reason = $4, since_ms = $5, until_ms = $6",
    )
    .bind(world_id)
    .bind(to_db(mute.character_id)?)
    .bind(mute.kind.as_str())
    .bind(&mute.reason)
    .bind(to_db(mute.since_ms)?)
    .bind(mute.until_ms.map(to_db).transpose()?)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        world_id,
        now_ms,
        CHAT_MUTE_ACTION,
        &mute.character_id.to_string(),
        &json!({
            "kind": mute.kind.as_str(),
            "reason": mute.reason,
            "until_ms": mute.until_ms,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn clear_mute(
    pool: &PgPool,
    world_id: &str,
    character_id: u64,
    now_ms: u64,
) -> Result<bool, StorageError> {
    let mut tx = pool.begin().await?;
    let removed = query("DELETE FROM chat_mutes WHERE world_id = $1 AND character_id = $2")
        .bind(world_id)
        .bind(to_db(character_id)?)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 1;
    audit::record(
        &mut tx,
        world_id,
        now_ms,
        CHAT_UNMUTE_ACTION,
        &character_id.to_string(),
        &json!({ "removed": removed }),
    )
    .await?;
    tx.commit().await?;
    Ok(removed)
}
