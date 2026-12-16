//! 저장소 포트: 엔진은 이 trait 만 안다 (PostgreSQL 은 어댑터 하나).

use std::fmt::Debug;

use async_trait::async_trait;
use living_world_domain::world::CatalogRows;
use living_world_protocol::{EventSeq, WorldEvent};

use crate::catalog::{ApplyReport, CatalogSnapshot};
use crate::error::StorageError;
use crate::model::{BattleRecord, BattleRecordMeta, PersistedWorld, RetentionLimits};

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

/// 카탈로그 저장소: 시드를 멱등 적용한다 (월드 상태와 다른 스키마, design/27).
#[async_trait]
pub trait CatalogStore: Send + Sync + Debug {
    /// 시드를 저장된 카탈로그와 행 단위로 비교해 달라진 행만 쓴다. 시드에서 사라진 ID 는 지우지 않고 은퇴 표시한다.
    /// 변경·번호·해시는 한 트랜잭션이고, 같은 시드를 다시 적용하면 변경 0건이다.
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn apply_catalog(
        &self,
        seed: &CatalogRows,
        source_commit: Option<&str>,
    ) -> Result<ApplyReport, StorageError>;

    /// 적용된 카탈로그를 읽는다 (엔진이 시작 때 한 번 읽어 메모리에 올린다).
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn load_catalog(&self) -> Result<CatalogSnapshot, StorageError>;
}

/// 전투 기록 저장소 (SRV-151): 쓰기는 전투가 끝날 때 한 번, 읽기는 목록·재생.
#[async_trait]
pub trait BattleRecordStore: Send + Sync + Debug {
    /// 기록을 쓰고 같은 캐릭터의 한도를 넘은 가장 오래된 기록을 지운다 (일반·보호 따로). 같은 `battle_id` 는 덮어쓴다.
    /// 지운 기록 수를 돌려준다.
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn save_battle_record(
        &self,
        world_id: &str,
        record: &BattleRecord,
        limits: RetentionLimits,
    ) -> Result<u32, StorageError>;

    /// 캐릭터의 기록 메타데이터를 최신순(전투 ID 큰 순)으로. `before` 가 있으면 그보다 작은 ID 만.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn list_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<Vec<BattleRecordMeta>, StorageError>;

    /// 기록 하나의 메타데이터와 압축 본문 (seed_log 는 읽지 않는다). 없으면 `None`.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn battle_record(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<(BattleRecordMeta, Vec<u8>)>, StorageError>;

    /// 서버 전용 seed_log (버그 재현·검증용). API 로 내보내지 않는다.
    ///
    /// # Errors
    /// DB 오류.
    async fn battle_seed_log(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<Vec<u8>>, StorageError>;

    /// `ended_at_ms` 가 `cutoff_ms` 보다 이른 기록을 모두 지운다 (90일 보관, 일일 정리). 지운 수.
    ///
    /// # Errors
    /// DB 오류.
    async fn prune_battle_records(&self, cutoff_ms: i64) -> Result<u64, StorageError>;

    /// 캐릭터가 지워졌을 때 그 기록을 모두 지운다. 지운 수.
    ///
    /// # Errors
    /// DB 오류.
    async fn delete_character_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
    ) -> Result<u64, StorageError>;
}
