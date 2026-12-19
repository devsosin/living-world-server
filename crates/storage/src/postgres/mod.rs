//! PostgreSQL + SQLx 어댑터. 쿼리는 런타임 검사(`query`)라 컴파일에 DB 가 필요 없다.

mod accounts;
mod ai_usage;
mod ai_worker_status;
mod audit;
mod battle;
mod catalog;
mod characters;
mod chat;
mod commands;
mod control;
mod events;
mod npc_memory;
mod numbers;
mod review;
mod snapshot;

use async_trait::async_trait;
use living_world_domain::ids::AccountId;
use living_world_domain::world::CatalogRows;
use living_world_protocol::{AiStatus, AiUsageRow, EventSeq, ReviewStatus, WorldEvent};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::accounts::{NewAccount, NewSession, RecoveryRecord, SessionRecord, TokenHash};
use crate::catalog::{ApplyReport, CatalogSnapshot};
use crate::chat::{ChatBlock, ChatMute, ChatReport, NewChatReport};
use crate::commands::{ClaimedCommand, CommandState, NewCommand, Submitted};
use crate::error::StorageError;
use crate::model::{
    AssignOutcome, AuditEntry, CharacterEvent, CharacterOwnership, NpcMemoryRecord,
};
use crate::model::{BattleRecord, BattleRecordMeta, PersistedWorld, RetentionLimits};
use crate::ops::{AuditQuery, LogEntry, LogQuery, PauseState};
use crate::port::{
    AccountStore, AdminAuditStore, AiUsageStore, AiWorkerStatusStore, BattleRecordStore,
    CatalogStore, CharacterRegistry, ChatStore, CommandQueue, NpcMemoryStore, OpsStore,
    ProposalReviewStore, WorldStorage,
};
use crate::review::{
    NewReview, ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewSubmitted, ReviewTransition,
};

/// 연결 풀 최대 크기 (월드 액터 쓰기 하나와 읽기 몇 개면 충분하다).
const MAX_CONNECTIONS: u32 = 5;

/// PostgreSQL 저장소.
#[derive(Debug, Clone)]
pub struct PgStorage {
    pool: PgPool,
}

impl PgStorage {
    /// `DATABASE_URL` 로 연결한다.
    ///
    /// # Errors
    /// 연결 실패.
    pub async fn connect(url: &str) -> Result<PgStorage, StorageError> {
        let pool = PgPoolOptions::new()
            .max_connections(MAX_CONNECTIONS)
            .connect(url)
            .await?;
        Ok(PgStorage { pool })
    }

    /// 만들어 둔 풀로 감싼다 (시험이 `#[sqlx::test]` 풀을 넘긴다).
    pub fn from_pool(pool: PgPool) -> PgStorage {
        PgStorage { pool }
    }

    /// `migrations/` 의 마이그레이션을 적용한다 (이미 적용한 것은 건너뛴다).
    ///
    /// # Errors
    /// 적용 실패나 적용한 파일의 체크섬 불일치.
    pub async fn migrate(&self) -> Result<(), StorageError> {
        sqlx::migrate!("../../migrations").run(&self.pool).await?;
        Ok(())
    }
}

#[async_trait]
impl WorldStorage for PgStorage {
    async fn load(&self, world_id: &str) -> Result<Option<PersistedWorld>, StorageError> {
        snapshot::load(&self.pool, world_id).await
    }

    async fn commit(
        &self,
        world_id: &str,
        events: &[CharacterEvent],
        world: &PersistedWorld,
    ) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;
        events::insert(&mut tx, world_id, events).await?;
        snapshot::replace(&mut tx, world_id, world).await?;
        characters::upsert(&mut tx, world_id, &world.characters).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn events_after(
        &self,
        world_id: &str,
        character_id: u64,
        after: EventSeq,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        events::after(&self.pool, world_id, character_id, after, limit).await
    }

    async fn recent_events(
        &self,
        world_id: &str,
        character_id: u64,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        events::recent(&self.pool, world_id, character_id, limit).await
    }
}

#[async_trait]
impl CharacterRegistry for PgStorage {
    async fn characters(&self, world_id: &str) -> Result<Vec<CharacterOwnership>, StorageError> {
        characters::ownership(&self.pool, world_id).await
    }

    async fn owned_by(&self, world_id: &str, owner: &AccountId) -> Result<Vec<u64>, StorageError> {
        characters::owned_by(&self.pool, world_id, owner).await
    }

    async fn assign_owner(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
    ) -> Result<AssignOutcome, StorageError> {
        let mut conn = self.pool.acquire().await?;
        characters::assign_owner(&mut conn, world_id, character_id, owner).await
    }

    async fn claim_character(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
        now_ms: u64,
    ) -> Result<AssignOutcome, StorageError> {
        characters::claim(&self.pool, world_id, character_id, owner, now_ms).await
    }
}

#[async_trait]
impl AccountStore for PgStorage {
    async fn create_account(&self, new: &NewAccount, now_ms: u64) -> Result<(), StorageError> {
        accounts::create(&self.pool, new, now_ms).await
    }

    async fn recovery_of(&self, lookup: &str) -> Result<Option<RecoveryRecord>, StorageError> {
        accounts::recovery_of(&self.pool, lookup).await
    }

    async fn open_session(
        &self,
        account: &AccountId,
        session: &NewSession,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        accounts::open(&self.pool, account, session, now_ms).await
    }

    async fn session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
    ) -> Result<Option<SessionRecord>, StorageError> {
        accounts::find(&self.pool, token_hash, now_ms).await
    }

    async fn extend_session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
        expires_at_ms: u64,
    ) -> Result<(), StorageError> {
        accounts::extend(&self.pool, token_hash, now_ms, expires_at_ms).await
    }

    async fn close_session(&self, token_hash: &TokenHash) -> Result<bool, StorageError> {
        accounts::close(&self.pool, token_hash).await
    }
}

#[async_trait]
impl AdminAuditStore for PgStorage {
    async fn audit_page(
        &self,
        world_id: &str,
        query: &AuditQuery,
    ) -> Result<Vec<AuditEntry>, StorageError> {
        audit::page(&self.pool, world_id, query).await
    }

    async fn record_audit(
        &self,
        world_id: &str,
        now_ms: u64,
        action: &str,
        subject: &str,
        detail: &Value,
    ) -> Result<(), StorageError> {
        let mut conn = self.pool.acquire().await?;
        audit::record(&mut conn, world_id, now_ms, action, subject, detail).await
    }
}

#[async_trait]
impl OpsStore for PgStorage {
    async fn event_log(
        &self,
        world_id: &str,
        query: &LogQuery,
    ) -> Result<Vec<LogEntry>, StorageError> {
        events::log(&self.pool, world_id, query).await
    }

    async fn pause_state(&self, world_id: &str) -> Result<Option<PauseState>, StorageError> {
        control::state(&self.pool, world_id).await
    }

    async fn set_paused(
        &self,
        world_id: &str,
        paused: bool,
        now_ms: u64,
        reason: Option<&str>,
    ) -> Result<bool, StorageError> {
        control::set_paused(&self.pool, world_id, paused, now_ms, reason).await
    }
}

#[async_trait]
impl ChatStore for PgStorage {
    async fn chat_blocks(&self, world_id: &str) -> Result<Vec<ChatBlock>, StorageError> {
        chat::blocks(&self.pool, world_id).await
    }

    async fn add_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        chat::add_block(&self.pool, world_id, account, blocked, now_ms).await
    }

    async fn remove_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
    ) -> Result<bool, StorageError> {
        chat::remove_block(&self.pool, world_id, account, blocked).await
    }

    async fn add_chat_report(
        &self,
        world_id: &str,
        report: NewChatReport,
        now_ms: u64,
    ) -> Result<u64, StorageError> {
        chat::add_report(&self.pool, world_id, &report, now_ms).await
    }

    async fn chat_reports(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<ChatReport>, StorageError> {
        chat::reports(&self.pool, world_id, limit).await
    }

    async fn chat_mutes(&self, world_id: &str) -> Result<Vec<ChatMute>, StorageError> {
        chat::mutes(&self.pool, world_id).await
    }

    async fn set_chat_mute(
        &self,
        world_id: &str,
        mute: &ChatMute,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        chat::set_mute(&self.pool, world_id, mute, now_ms).await
    }

    async fn clear_chat_mute(
        &self,
        world_id: &str,
        character_id: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        chat::clear_mute(&self.pool, world_id, character_id, now_ms).await
    }
}

#[async_trait]
impl CatalogStore for PgStorage {
    async fn apply_catalog(
        &self,
        seed: &CatalogRows,
        source_commit: Option<&str>,
    ) -> Result<ApplyReport, StorageError> {
        catalog::apply(&self.pool, seed, source_commit).await
    }

    async fn load_catalog(&self) -> Result<CatalogSnapshot, StorageError> {
        catalog::load(&self.pool).await
    }
}

#[async_trait]
impl CommandQueue for PgStorage {
    async fn submit(&self, command: NewCommand, now_ms: u64) -> Result<Submitted, StorageError> {
        commands::submit(&self.pool, command, now_ms).await
    }

    async fn claim(
        &self,
        world_id: &str,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<Option<ClaimedCommand>, StorageError> {
        commands::claim(&self.pool, world_id, consumer, lease_ms, now_ms).await
    }

    async fn heartbeat(
        &self,
        id: u64,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        commands::heartbeat(&self.pool, id, consumer, lease_ms, now_ms).await
    }

    async fn complete(
        &self,
        id: u64,
        consumer: &str,
        failed: bool,
        outcome: Value,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        commands::complete(&self.pool, id, consumer, failed, outcome, now_ms).await
    }

    async fn state(&self, id: u64) -> Result<Option<CommandState>, StorageError> {
        commands::state(&self.pool, id).await
    }

    async fn purge_finished(&self, finished_before_ms: u64) -> Result<u64, StorageError> {
        commands::purge_finished(&self.pool, finished_before_ms).await
    }
}

#[async_trait]
impl BattleRecordStore for PgStorage {
    async fn save_battle_record(
        &self,
        world_id: &str,
        record: &BattleRecord,
        limits: RetentionLimits,
    ) -> Result<u32, StorageError> {
        battle::save(&self.pool, world_id, record, limits).await
    }

    async fn list_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<Vec<BattleRecordMeta>, StorageError> {
        battle::list(&self.pool, world_id, character_id, before, limit).await
    }

    async fn battle_record(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<(BattleRecordMeta, Vec<u8>)>, StorageError> {
        battle::get(&self.pool, world_id, battle_id).await
    }

    async fn battle_seed_log(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        battle::seed_log(&self.pool, world_id, battle_id).await
    }

    async fn prune_battle_records(&self, cutoff_ms: i64) -> Result<u64, StorageError> {
        battle::prune(&self.pool, cutoff_ms).await
    }

    async fn delete_character_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
    ) -> Result<u64, StorageError> {
        battle::delete_character(&self.pool, world_id, character_id).await
    }
}

#[async_trait]
impl AiUsageStore for PgStorage {
    async fn add_ai_usage(&self, world_id: &str, rows: &[AiUsageRow]) -> Result<(), StorageError> {
        ai_usage::add(&self.pool, world_id, rows).await
    }

    async fn ai_usage(
        &self,
        world_id: &str,
        from_day: &str,
        to_day: &str,
    ) -> Result<Vec<AiUsageRow>, StorageError> {
        ai_usage::range(&self.pool, world_id, from_day, to_day).await
    }
}

#[async_trait]
impl NpcMemoryStore for PgStorage {
    async fn save_npc_memories(
        &self,
        world_id: &str,
        records: &[NpcMemoryRecord],
    ) -> Result<(), StorageError> {
        npc_memory::save(&self.pool, world_id, records).await
    }

    async fn npc_memories(&self, world_id: &str) -> Result<Vec<NpcMemoryRecord>, StorageError> {
        npc_memory::load(&self.pool, world_id).await
    }
}

#[async_trait]
impl AiWorkerStatusStore for PgStorage {
    async fn put_ai_worker_status(
        &self,
        world_id: &str,
        at_ms: u64,
        status: &AiStatus,
    ) -> Result<(), StorageError> {
        ai_worker_status::put(&self.pool, world_id, at_ms, status).await
    }

    async fn ai_worker_status(
        &self,
        world_id: &str,
    ) -> Result<Option<(u64, AiStatus)>, StorageError> {
        ai_worker_status::get(&self.pool, world_id).await
    }
}

#[async_trait]
impl ProposalReviewStore for PgStorage {
    async fn submit_review(
        &self,
        review: NewReview,
        now_ms: u64,
    ) -> Result<ReviewSubmitted, StorageError> {
        review::submit(&self.pool, review, now_ms).await
    }

    async fn list_reviews(
        &self,
        world_id: &str,
        status: Option<ReviewStatus>,
        limit: u32,
    ) -> Result<Vec<ReviewRecord>, StorageError> {
        review::list(&self.pool, world_id, status, limit).await
    }

    async fn review(&self, world_id: &str, id: u64) -> Result<Option<ReviewRecord>, StorageError> {
        review::get(&self.pool, world_id, id).await
    }

    async fn review_audit(
        &self,
        world_id: &str,
        id: u64,
    ) -> Result<Vec<ReviewAuditRecord>, StorageError> {
        review::audit(&self.pool, world_id, id).await
    }

    async fn transition_review(
        &self,
        world_id: &str,
        id: u64,
        transition: ReviewTransition,
        now_ms: u64,
    ) -> Result<ReviewChange, StorageError> {
        review::transition(&self.pool, world_id, id, transition, now_ms).await
    }
}
