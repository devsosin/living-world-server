//! 저장소 포트: 엔진은 이 trait 만 안다 (PostgreSQL 은 어댑터 하나).

use std::fmt::Debug;

use async_trait::async_trait;
use living_world_protocol::{EventSeq, WorldEvent};

use crate::error::StorageError;
use crate::model::PersistedWorld;

/// 월드 저장소. 쓰기는 `commit` 하나뿐이고 이벤트와 저장본이 한 트랜잭션이다.
#[async_trait]
pub trait WorldStorage: Send + Sync + Debug {
    /// 월드의 가장 최근 저장본 (없으면 새 월드).
    ///
    /// # Errors
    /// DB 오류나 깨진 저장본.
    async fn load(&self, world_id: &str) -> Result<Option<PersistedWorld>, StorageError>;

    /// 새 이벤트와 저장본을 한 번에 원자적으로 쓴다. 같은 이벤트를 다시 보내도 중복되지 않는다(재시도 안전).
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn commit(
        &self,
        world_id: &str,
        events: &[WorldEvent],
        world: &PersistedWorld,
    ) -> Result<(), StorageError>;

    /// `after` 보다 큰 순번의 이벤트를 순번 순으로 최대 `limit` 개.
    ///
    /// # Errors
    /// DB 오류나 깨진 이벤트.
    async fn events_after(
        &self,
        world_id: &str,
        after: EventSeq,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError>;

    /// 가장 최근 이벤트 `limit` 개를 오래된 것부터.
    ///
    /// # Errors
    /// DB 오류나 깨진 이벤트.
    async fn recent_events(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError>;
}
