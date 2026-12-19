//! 저장소 포트: 엔진은 이 trait 만 안다 (PostgreSQL 은 어댑터 하나).

use std::fmt::Debug;

use async_trait::async_trait;
use living_world_domain::ids::AccountId;
use living_world_domain::world::CatalogRows;
use living_world_protocol::{AiStatus, AiUsageRow, EventSeq, ReviewStatus, WorldEvent};
use serde_json::Value;

use crate::accounts::{NewAccount, NewSession, RecoveryRecord, SessionRecord, TokenHash};
use crate::catalog::{ApplyReport, CatalogSnapshot};
use crate::chat::{ChatBlock, ChatMute, ChatReport, NewChatReport};
use crate::commands::{ClaimedCommand, CommandState, NewCommand, Submitted};
use crate::error::StorageError;
use crate::model::{
    AssignOutcome, AuditEntry, BattleRecord, BattleRecordMeta, CharacterEvent, CharacterOwnership,
    NpcMemoryRecord, PersistedWorld, RetentionLimits,
};
use crate::ops::{AuditQuery, LogEntry, LogQuery, PauseState};
use crate::review::{
    NewReview, ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewSubmitted, ReviewTransition,
};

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
        events: &[CharacterEvent],
        world: &PersistedWorld,
    ) -> Result<(), StorageError>;

    /// 캐릭터의 기록에서 `after` 보다 큰 순번의 이벤트를 순번 순으로 최대 `limit` 개.
    ///
    /// # Errors
    /// DB 오류나 깨진 이벤트.
    async fn events_after(
        &self,
        world_id: &str,
        character_id: u64,
        after: EventSeq,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError>;

    /// 캐릭터의 기록에서 가장 최근 이벤트 `limit` 개를 오래된 것부터.
    ///
    /// # Errors
    /// DB 오류나 깨진 이벤트.
    async fn recent_events(
        &self,
        world_id: &str,
        character_id: u64,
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

/// 내부 명령 큐 (D-105 A): 워커가 제출하고 world-engine 이 집어 처리한다. 시각(`now_ms`)은 호출한 쪽이 주어
/// 구현이 시계를 모른다(시험이 시간을 정한다). 메모리 구현과 PostgreSQL 구현이 같은 규칙을 지킨다.
#[async_trait]
pub trait CommandQueue: Send + Sync + Debug {
    /// 명령을 넣는다. 같은 월드·같은 멱등 키가 이미 있으면 `Duplicate` 로 아무것도 넣지 않는다.
    ///
    /// # Errors
    /// DB 오류.
    async fn submit(&self, command: NewCommand, now_ms: u64) -> Result<Submitted, StorageError>;

    /// 가장 오래된 처리 가능한 명령 하나를 `consumer` 의 이름으로 집는다 (`queued` 이거나 lease 가 만료된 `leased`).
    /// lease 는 `now_ms + lease_ms` 까지다. 집어 간 횟수가 `MAX_ATTEMPTS` 를 넘은 명령은 집지 않고 `failed` 로 끝낸다.
    ///
    /// # Errors
    /// DB 오류.
    async fn claim(
        &self,
        world_id: &str,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<Option<ClaimedCommand>, StorageError>;

    /// lease 를 연장한다. lease 를 잃었거나(다른 처리자가 집었거나) 이미 끝났으면 `false`.
    ///
    /// # Errors
    /// DB 오류.
    async fn heartbeat(
        &self,
        id: u64,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError>;

    /// 결과를 쓰고 끝낸다 (`outcome` 은 `protocol::CommandOutcome` 의 JSON). lease 를 가진 처리자만 끝낼 수 있고,
    /// 이미 끝났거나 lease 를 잃었으면 `false` 라 결과가 두 번 쓰이지 않는다.
    ///
    /// # Errors
    /// DB 오류.
    async fn complete(
        &self,
        id: u64,
        consumer: &str,
        failed: bool,
        outcome: Value,
        now_ms: u64,
    ) -> Result<bool, StorageError>;

    /// 명령의 상태 (없으면 `None`).
    ///
    /// # Errors
    /// DB 오류.
    async fn state(&self, id: u64) -> Result<Option<CommandState>, StorageError>;

    /// `finished_before_ms` 이전에 끝난(`done`·`failed`) 행을 지우고 지운 수를 돌려준다.
    /// 멱등 키가 풀리므로 키는 시간 구간(버킷)을 담아야 한다.
    ///
    /// # Errors
    /// DB 오류.
    async fn purge_finished(&self, finished_before_ms: u64) -> Result<u64, StorageError>;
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

/// AI 사용량 저장소 (SRV-177, D-118): 일별 집계를 더하고(`add`) 기간으로 읽는다. 날짜는 `YYYY-MM-DD`(UTC).
/// 비용은 쌓을 때 값이 정해져 나중에 단가가 바뀌어도 과거는 그대로다.
#[async_trait]
pub trait AiUsageStore: Send + Sync + Debug {
    /// 행을 키(월드·날짜·계층·공급자·모델·모드)별로 더한다. 한 트랜잭션이다.
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn add_ai_usage(&self, world_id: &str, rows: &[AiUsageRow]) -> Result<(), StorageError>;

    /// `from_day..=to_day` 의 행을 날짜 순으로.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn ai_usage(
        &self,
        world_id: &str,
        from_day: &str,
        to_day: &str,
    ) -> Result<Vec<AiUsageRow>, StorageError>;
}

/// NPC 기억 저장소 (SRV-349): ai-worker 의 대사 컨텍스트 요약을 재시작 뒤에도 남긴다. 권위 있는 월드 상태가 아니다.
#[async_trait]
pub trait NpcMemoryStore: Send + Sync + Debug {
    /// NPC 별 기억을 덮어쓴다(없으면 만든다). 한 트랜잭션이다.
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn save_npc_memories(
        &self,
        world_id: &str,
        records: &[NpcMemoryRecord],
    ) -> Result<(), StorageError>;

    /// 월드의 저장된 NPC 기억 전부 (NPC ID 순).
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn npc_memories(&self, world_id: &str) -> Result<Vec<NpcMemoryRecord>, StorageError>;
}

/// ai-worker 상태 보고 저장소 (SRV-345, D-900): 월드당 최신 스냅샷 한 건을 덮어쓰고 읽는다.
#[async_trait]
pub trait AiWorkerStatusStore: Send + Sync + Debug {
    /// 상태 스냅샷을 덮어쓴다 (`at_ms` 는 보고 시각, Unix 밀리초).
    ///
    /// # Errors
    /// DB 오류.
    async fn put_ai_worker_status(
        &self,
        world_id: &str,
        at_ms: u64,
        status: &AiStatus,
    ) -> Result<(), StorageError>;

    /// 마지막 보고 `(시각, 스냅샷)`. 한 번도 없으면 `None`.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn ai_worker_status(
        &self,
        world_id: &str,
    ) -> Result<Option<(u64, AiStatus)>, StorageError>;
}

/// 캐릭터 소유 장부 (D-184): 어느 계정이 어느 캐릭터를 가졌나. 캐릭터 상태 자체는 `WorldStorage::commit` 이 쓰고,
/// 소유는 여기서만 바뀐다 (상태를 다시 저장해도 소유가 지워지지 않는다). 계정이 어떻게 로그인했는지는 모른다.
#[async_trait]
pub trait CharacterRegistry: Send + Sync + Debug {
    /// 월드의 모든 캐릭터와 소유 현황 (캐릭터 번호 순).
    ///
    /// # Errors
    /// DB 오류.
    async fn characters(&self, world_id: &str) -> Result<Vec<CharacterOwnership>, StorageError>;

    /// 월드의 기본 캐릭터 (번호가 가장 작은 캐릭터, 엔진의 `Roster::primary` 와 같은 규칙). 월드의 이야기 흐름(AI 연출 서술 대상)은
    /// 이 캐릭터의 이벤트 기록이다. 캐릭터가 아직 없으면 `None`.
    ///
    /// # Errors
    /// DB 오류.
    async fn primary_character(&self, world_id: &str) -> Result<Option<u64>, StorageError> {
        let all = self.characters(world_id).await?;
        Ok(all.first().map(|entry| entry.character_id))
    }

    /// 계정이 가진 캐릭터 번호 (번호 순).
    ///
    /// # Errors
    /// DB 오류.
    async fn owned_by(&self, world_id: &str, owner: &AccountId) -> Result<Vec<u64>, StorageError>;

    /// 소유 없는 캐릭터를 계정에 묶는다. 이미 소유자가 있으면 바꾸지 않는다 (선점 방지).
    ///
    /// # Errors
    /// DB 오류.
    async fn assign_owner(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
    ) -> Result<AssignOutcome, StorageError>;

    /// 관리자 claim: `assign_owner` 와 같은 규칙으로 묶고, 결과(거절 포함)를 감사 기록에 **같은 트랜잭션으로** 남긴다.
    ///
    /// # Errors
    /// DB 오류.
    async fn claim_character(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
        now_ms: u64,
    ) -> Result<AssignOutcome, StorageError>;
}

/// 관리자 조작 감사 기록. 소유 장부를 바꾸는 조작은 자기 트랜잭션 안에서 쓰고(`claim_character` 등), 그 밖의 조작은 `record_audit` 로 남긴다.
/// 지우거나 고치는 길은 없다.
#[async_trait]
pub trait AdminAuditStore: Send + Sync + Debug {
    /// 조건에 맞는 감사 기록을 최신 순(ID 내림차순)으로 최대 `query.limit` 줄.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn audit_page(
        &self,
        world_id: &str,
        query: &AuditQuery,
    ) -> Result<Vec<AuditEntry>, StorageError>;

    /// 최신 순 감사 기록 최대 `limit` 줄.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn audit_entries(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<AuditEntry>, StorageError> {
        let query = AuditQuery {
            limit,
            ..AuditQuery::default()
        };
        self.audit_page(world_id, &query).await
    }

    /// 감사 한 줄을 단독으로 남긴다 (상태 변경이 이 저장소 밖에 있는 조작용: 쓴 뒤 변경한다).
    ///
    /// # Errors
    /// DB 오류.
    async fn record_audit(
        &self,
        world_id: &str,
        now_ms: u64,
        action: &str,
        subject: &str,
        detail: &Value,
    ) -> Result<(), StorageError>;
}

/// 운영 도구 저장소 (SRV-78): 감사 기록에 더해 이벤트 로그 탐색과 월드 일시정지 상태.
#[async_trait]
pub trait OpsStore: AdminAuditStore {
    /// 조건에 맞는 이벤트 로그를 최신 순으로 최대 `query.limit` 줄 (캐릭터를 가리지 않으면 모든 캐릭터의 기록을 섞어 저장 시각 순).
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn event_log(
        &self,
        world_id: &str,
        query: &LogQuery,
    ) -> Result<Vec<LogEntry>, StorageError>;

    /// 월드의 일시정지 상태 (한 번도 바뀐 적 없으면 `None`).
    ///
    /// # Errors
    /// DB 오류.
    async fn pause_state(&self, world_id: &str) -> Result<Option<PauseState>, StorageError>;

    /// 일시정지를 걸거나(`true`) 푼다. 상태가 실제로 바뀌면 변경과 감사 기록(`WORLD_PAUSE_ACTION`·`WORLD_RESUME_ACTION`,
    /// `detail` 은 `reason`)을 한 트랜잭션으로 쓰고 `true`, 이미 그 상태면 아무것도 쓰지 않고 `false`.
    ///
    /// # Errors
    /// DB 오류.
    async fn set_paused(
        &self,
        world_id: &str,
        paused: bool,
        now_ms: u64,
        reason: Option<&str>,
    ) -> Result<bool, StorageError>;
}

/// AI 제안 검토 큐 (SRV-179, D-111): 제안을 쌓고 관리자의 결정을 상태 전이로 남긴다. 모든 전이는 한 트랜잭션에서 감사 기록과 함께 쓰이고,
/// 현재 상태가 `from` 일 때만 일어나 같은 항목을 두 번 결정할 수 없다.
#[async_trait]
pub trait ProposalReviewStore: Send + Sync + Debug {
    /// 대기 상태로 넣고 `submitted` 감사 기록을 남긴다. 같은 월드·제안 ID 가 이미 있으면 아무것도 넣지 않는다.
    ///
    /// # Errors
    /// DB 오류.
    async fn submit_review(
        &self,
        review: NewReview,
        now_ms: u64,
    ) -> Result<ReviewSubmitted, StorageError>;

    /// 항목 목록 (`status` 가 있으면 그 상태만), 오래된 것부터 최대 `limit` 개.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn list_reviews(
        &self,
        world_id: &str,
        status: Option<ReviewStatus>,
        limit: u32,
    ) -> Result<Vec<ReviewRecord>, StorageError>;

    /// 항목 하나.
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn review(&self, world_id: &str, id: u64) -> Result<Option<ReviewRecord>, StorageError>;

    /// 항목의 감사 기록 (시간순).
    ///
    /// # Errors
    /// DB 오류나 깨진 행.
    async fn review_audit(
        &self,
        world_id: &str,
        id: u64,
    ) -> Result<Vec<ReviewAuditRecord>, StorageError>;

    /// 상태를 한 번 바꾼다 (`transition.from` 일 때만). 바뀌면 새 항목을 돌려준다.
    ///
    /// # Errors
    /// DB 오류. 실패하면 아무것도 쓰이지 않는다.
    async fn transition_review(
        &self,
        world_id: &str,
        id: u64,
        transition: ReviewTransition,
        now_ms: u64,
    ) -> Result<ReviewChange, StorageError>;
}

/// 계정·세션 장부 (D-182 A). 어떤 로그인 방식(게스트·이메일·소셜)이든 같은 계정에 연결하므로 계정은 불투명 ID 만 안다.
/// 토큰·복구 코드의 평문은 받지 않는다 (해시만).
#[async_trait]
pub trait AccountStore: Send + Sync + Debug {
    /// 계정과 첫 세션을 한 번에 만든다.
    ///
    /// # Errors
    /// DB 오류.
    async fn create_account(&self, new: &NewAccount, now_ms: u64) -> Result<(), StorageError>;

    /// 복구 코드 앞부분으로 계정을 찾는다 (없으면 `None`).
    ///
    /// # Errors
    /// DB 오류.
    async fn recovery_of(&self, lookup: &str) -> Result<Option<RecoveryRecord>, StorageError>;

    /// 있는 계정에 세션을 더한다 (복구). 만료된 세션 행도 이때 치운다.
    ///
    /// # Errors
    /// DB 오류.
    async fn open_session(
        &self,
        account: &AccountId,
        session: &NewSession,
        now_ms: u64,
    ) -> Result<(), StorageError>;

    /// 만료되지 않은 세션 (없거나 만료됐으면 `None`).
    ///
    /// # Errors
    /// DB 오류.
    async fn session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
    ) -> Result<Option<SessionRecord>, StorageError>;

    /// 슬라이딩 갱신: 마지막 사용 시각과 만료 시각을 민다.
    ///
    /// # Errors
    /// DB 오류.
    async fn extend_session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
        expires_at_ms: u64,
    ) -> Result<(), StorageError>;

    /// 세션을 닫는다 (로그아웃). 있었으면 `true`.
    ///
    /// # Errors
    /// DB 오류.
    async fn close_session(&self, token_hash: &TokenHash) -> Result<bool, StorageError>;
}

/// 채팅 차단·신고·음소거 (D-192·D-193 A). 차단은 받는 쪽 계정 기준이고, 신고는 기록만 한다.
/// 음소거 설정·해제는 한 트랜잭션으로 감사 기록(`admin_audit`)과 함께 쓰인다.
#[async_trait]
pub trait ChatStore: Send + Sync + Debug {
    /// 월드의 모든 차단 (시작 때 한 번 읽어 엔진이 메모리에 둔다).
    ///
    /// # Errors
    /// DB 오류.
    async fn chat_blocks(&self, world_id: &str) -> Result<Vec<ChatBlock>, StorageError>;

    /// 차단을 더한다. 이미 있으면 `false` (멱등).
    ///
    /// # Errors
    /// DB 오류.
    async fn add_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError>;

    /// 차단을 푼다. 없었으면 `false`.
    ///
    /// # Errors
    /// DB 오류.
    async fn remove_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
    ) -> Result<bool, StorageError>;

    /// 신고를 기록하고 번호를 돌려준다. 같은 신고자가 같은 글을 되풀이하면 처음 번호를 돌려준다.
    ///
    /// # Errors
    /// DB 오류.
    async fn add_chat_report(
        &self,
        world_id: &str,
        report: NewChatReport,
        now_ms: u64,
    ) -> Result<u64, StorageError>;

    /// 최신 순 신고 최대 `limit` 건.
    ///
    /// # Errors
    /// DB 오류.
    async fn chat_reports(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<ChatReport>, StorageError>;

    /// 걸려 있는 음소거·정지 (만료된 것도 지우기 전까지 남아 있다, 캐릭터 번호 순).
    ///
    /// # Errors
    /// DB 오류.
    async fn chat_mutes(&self, world_id: &str) -> Result<Vec<ChatMute>, StorageError>;

    /// 음소거·정지를 건다 (이미 있으면 바꾼다). 감사 기록과 같은 트랜잭션이다.
    ///
    /// # Errors
    /// DB 오류.
    async fn set_chat_mute(
        &self,
        world_id: &str,
        mute: &ChatMute,
        now_ms: u64,
    ) -> Result<(), StorageError>;

    /// 음소거·정지를 푼다. 걸려 있지 않았으면 `false`. 감사 기록(`removed`)은 어느 쪽이든 남는다.
    ///
    /// # Errors
    /// DB 오류.
    async fn clear_chat_mute(
        &self,
        world_id: &str,
        character_id: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError>;
}
