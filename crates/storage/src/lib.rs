//! 저장소: 포트(`WorldStorage`)와 구현 — PostgreSQL + SQLx 어댑터, 시험용 메모리 구현.
//! SQL 은 이 crate 안에만 있고 domain·rules 는 SQL 을 모른다.

mod accounts;
mod catalog;
mod chat;
mod commands;
mod error;
mod memory;
mod model;
mod ops;
mod port;
mod postgres;
mod review;

pub use accounts::{NewAccount, NewSession, RecoveryRecord, SessionRecord, TokenHash};
pub use catalog::{ApplyReport, CatalogChange, CatalogSnapshot, ChangeOp, StoredRow, short_hash};
pub use chat::{
    CHAT_MUTE_ACTION, CHAT_UNMUTE_ACTION, ChatBlock, ChatMute, ChatReport, MuteKind, NewChatReport,
};
pub use commands::{ClaimedCommand, CommandState, MAX_ATTEMPTS, NewCommand, Submitted};
pub use error::StorageError;
pub use memory::{
    MemoryAiUsage, MemoryAiWorkerStatus, MemoryBattleRecords, MemoryNpcMemory, MemoryReviews,
    MemoryStorage,
};
pub use model::{
    AssignOutcome, AuditEntry, BattleRecord, BattleRecordMeta, CLAIM_ACTION, CharacterEvent,
    CharacterOwnership, CharacterRecord, DocRecord, JobRecord, NpcMemoryRecord, PersistedWorld,
    RetentionLimits, RoamerRecord,
};
pub use ops::{
    AuditQuery, EVENT_CANCEL_ACTION, LogCursor, LogEntry, LogQuery, PAGE_MAX, PauseState,
    WORLD_PAUSE_ACTION, WORLD_RESUME_ACTION,
};
pub use port::{
    AccountStore, AdminAuditStore, AiUsageStore, AiWorkerStatusStore, BattleRecordStore,
    CatalogStore, CharacterRegistry, ChatStore, CommandQueue, NpcMemoryStore, OpsStore,
    ProposalReviewStore, WorldStorage,
};
pub use postgres::PgStorage;
pub use review::{
    NewReview, ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewSubmitted, ReviewTransition,
};
