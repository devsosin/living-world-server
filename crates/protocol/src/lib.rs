//! 서버·클라이언트·워커가 함께 쓰는 계약(wire 타입): 행동 요청·응답, 오류, 확정 이벤트, 스냅샷, 전투 프레임·입력.
//!
//! 이 crate 는 `domain` 만 알고 I/O 가 없다. 모든 JSON 필드는 `snake_case`, 열거형 값은
//! `snake_case`(오류 코드만 `SCREAMING_SNAKE_CASE`), 게임 시각은 게임 초 단위 정수다.
//! TypeScript 로 옮기기 쉽도록 태그가 있는 열거형은 `type`/`kind`/`status` 한 필드로 구분한다.
//!
//! **버전 규칙**: 필드·값을 지우거나 의미를 바꾸면 [`PROTOCOL_VERSION`] 을 올린다.
//! 필드·열거형 값 추가는 올리지 않으며, 클라이언트는 모르는 필드를 무시한다.

pub mod account;
pub mod action;
pub mod ai;
mod allocation_preview;
pub mod battle;
mod catalog_index;
pub mod chat;
pub mod codex;
pub mod dialogue;
pub mod discovery;
pub mod error;
pub mod event;
pub mod explore;
pub mod formation;
pub mod growth;
mod ids;
pub mod item;
pub mod job;
pub mod party;
pub mod path;
pub mod pause;
pub mod quest;
pub mod rest;
pub mod snapshot;
pub mod squad;
pub mod trade;
mod version;
pub mod world;

pub use account::{
    CharacterBrief, CharacterCreated, CreateCharacter, GuestAccount, Me, RecoverRequest, Secret,
    SessionGrant,
};
pub use action::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ActionResponse, TrapChoice,
};
pub use ai::{
    AiBudget, AiLayer, AiMode, AiStatus, AiUsageRow, AiUsageSummary, AiView, Breaker,
    DecisionSource, EventStaging, LayerStats, ProposalBody, ProposalDecided, ProposalEnvelope,
    ProviderAuth, RejectReason, ReviewAction, ReviewApproved, ReviewAuditEntry, ReviewDetail,
    ReviewEdit, ReviewItem, ReviewList, ReviewReject, ReviewStatus, StagingProposal, UsageTotals,
    WORKER_STALE_MS, WorkerReport,
};
pub use allocation_preview::{AllocationPreview, StatAllocationPreview};
pub use battle::{
    BattleActionAccepted, BattleActionRequest, BattleActionResponse, BattleDelta, BattleEndInfo,
    BattleFrame, BattleId, BattleInput, BattleMessage, BattlePlace, BattleRecordList,
    BattleRecordQuery, BattleRecordSummary, BattleReplay, BattleResult, BattleSetting, BattleSide,
    BattleSnapshot, BattleStartInfo, DeltaCooldowns, DeltaUnit, REPLAY_FORMAT_VERSION,
    REPLAY_KEYFRAME_INTERVAL, Recorder, TamedInfo, UnitAppearance, UnitRecordInfo, UnitSlots,
};
pub use catalog_index::CatalogIndex;
pub use chat::{
    BlockList, BlockRequest, CHAT_HISTORY_LEN, CHAT_MAX_CHARS, CHAT_RATE_LIMIT,
    CHAT_RATE_WINDOW_MS, CHAT_REASON_MAX_CHARS, CHAT_RETENTION_MS, ChatChannel, ChatHistory,
    ChatHistoryQuery, ChatMessage, ChatPush, ChatSendRequest, ChatSender, ChatSent, ReportAccepted,
    ReportRequest,
};
pub use codex::{CodexDetail, CodexEntry, CodexIndex, CodexQuery, CodexTable, CodexTableCount};
pub use dialogue::{
    ClassOffer, ClassOfferSource, DialogueChoiceView, DialogueOutcome, DialogueText, LineSource,
    NpcHere, OpenDialogue,
};
pub use discovery::{ExplorationHint, ExplorationView, SpecialAction, SpecialActionKind};
pub use error::{ApiError, ErrorCode};
pub use event::{
    CatchUp, CatchUpReason, EncounterSource, EventBody, EventKind, EventsPage, EventsQuery,
    Highlight, HighlightKind, Narration, NarrationTrigger, NearbyMessage, SessionMessage,
    SkillSeenSource, StateChangeCause, WorldEvent,
};
pub use explore::{
    DiscoveredPlace, DungeonEntrance, DungeonStatus, DungeonSummary, DungeonView, PlaceKind,
    PlacesView, RoomChoice, RoomKind, RoomResult, RoomView, SkillChange, TrailHint, TrailView,
};
pub use formation::{FormationGrid, FormationRequest, FormationView};
pub use growth::{
    AutoTrainingKind, AutoTrainingView, CharacterJob, ClassOption, LevelRange, MasteryFill,
    PassiveView, SkillDef, SkillKind, SkillProgress, StartingWeaponOption, StatKey,
    TrainingStopReason, TrainingWindowCloseReason, TrainingWindowView, WeaponProficiency,
};
pub use ids::{CandidateId, DungeonId, PlaceId, RoomId, ShopId, TavernId, TrailId};
pub use item::{
    EquipSlot, EquipmentView, InventoryView, ItemDef, ItemKind, ItemRarity, ItemSource,
    PendingLoot, WeaponType,
};
pub use job::{Command, CommandOutcome, JobId, JobTarget};
pub use living_world_domain::monster::{Rarity, StatRolls, TraitInfo, UnitTraitDef, Variant};
pub use living_world_domain::unit::{FormationCell, GridCell};
pub use party::{
    InviteEnd, MoveEnd, PartyInviteView, PartyMemberView, PartyMoveState, PartyMoveView, PartyView,
};
pub use path::{
    ModeSwitch, MoveMode, MoveModeReason, PathPreview, PathPreviewQuery, PathPreviewResponse,
    PathSegment, PathView,
};
pub use pause::{PauseReason, PausedMove};
pub use quest::{QuestOfferProposal, QuestView};
pub use rest::{RestEndReason, RestPlace, RestView};
pub use snapshot::{
    Attitude, Bearing, Encounter, Movement, NearbyEntry, NearbyId, NearbyKind, NearbySize,
    NearbyTier, NearbyView, Snapshot, Trend, WorldClock,
};
pub use snapshot::{
    Catalog, CharacterView, NearbyPlayerView, PartyPlayerView, PlayerFacts, PlayerView, SceneView,
    Viewer, visible_players,
};
pub use squad::{
    ArmyView, BondReason, DEFAULT_MORALE, JobPromotionView, JobSummary, MoraleReason, PromoteBlock,
    PromotionCount, PromotionProgress, UnitJobView, UnitSkillDef, UnitSkillKind, UnitSkillState,
    UnitView, UpkeepPreview, UpkeepShortfall,
};
pub use trade::{
    BulkFilter, MercenaryCandidate, RecruitBlock, SHOP_SELL_RATE_DEFAULT, ShopStock, ShopView,
    TavernView, TradeKind,
};
pub use version::{EventSeq, IdempotencyKey, PROTOCOL_VERSION, StateVersion};
pub use world::{
    ChiefActionKind, ContributionKind, ContributionView, FactionView, TerritoryView, WarOutcome,
    WarSide, WarStatus, WorldEventId, WorldEventOutcome, WorldEventState, WorldEventSummary,
    WorldView,
};

#[cfg(test)]
mod tests;
