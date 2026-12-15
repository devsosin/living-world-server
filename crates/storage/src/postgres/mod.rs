//! PostgreSQL + SQLx 어댑터. 쿼리는 런타임 검사(`query`)라 컴파일에 DB 가 필요 없다.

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
use crate::model::PersistedWorld;
use crate::port::{CatalogStore, WorldStorage};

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
