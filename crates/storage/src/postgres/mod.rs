//! PostgreSQL + SQLx 어댑터. 쿼리는 런타임 검사(`query`)라 컴파일에 DB 가 필요 없다.

mod battle;
mod catalog;
mod events;
mod numbers;
mod snapshot;

use async_trait::async_trait;
use living_world_domain::world::CatalogRows;
use living_world_protocol::{EventSeq, WorldEvent};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::catalog::{ApplyReport, CatalogSnapshot};
use crate::error::StorageError;
use crate::model::{BattleRecord, BattleRecordMeta, PersistedWorld, RetentionLimits};
use crate::port::{BattleRecordStore, CatalogStore, WorldStorage};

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
        events: &[WorldEvent],
        world: &PersistedWorld,
    ) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;
        events::insert(&mut tx, world_id, events).await?;
        snapshot::replace(&mut tx, world_id, world).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn events_after(
        &self,
        world_id: &str,
        after: EventSeq,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        events::after(&self.pool, world_id, after, limit).await
    }

    async fn recent_events(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        events::recent(&self.pool, world_id, limit).await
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
