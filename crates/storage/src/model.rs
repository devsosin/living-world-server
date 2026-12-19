//! 저장 레코드. SQL 도 도메인 타입도 모른다: 월드 상태는 엔진이 만든 JSON 문서로 받는다.

use living_world_domain::ids::AccountId;
use living_world_protocol::WorldEvent;
use serde_json::Value;

/// 감사 기록의 조작 이름: 관리자 claim.
pub const CLAIM_ACTION: &str = "claim_character";

/// 월드 한 개의 저장본: 시계·상태 문서·예약 작업·배회 개체 상태.
#[derive(Debug, Clone, PartialEq)]
pub struct PersistedWorld {
    /// 이 저장본에 반영된 마지막 이벤트 순번.
    pub last_seq: u64,
    pub state_version: u64,
    /// 저장 시점의 게임 시각(게임 초).
    pub game_time: u64,
    /// 실제 1초당 게임 초.
    pub time_scale: f64,
    /// 시계가 흐르는 중이었나 (전투 중 멈춤이면 `false`).
    pub clock_running: bool,
    /// 저장 시점의 실제 시각(Unix 밀리초). 재시작 때 꺼진 시간을 이것으로 잰다.
    pub saved_at_ms: u64,
    /// 엔진이 정한 상태 문서.
    pub state: Value,
    pub jobs: Vec<JobRecord>,
    pub roamers: Vec<RoamerRecord>,
    /// 세력·영토·사건 상태 (SRV-39). 문서의 모양은 엔진이 정한다.
    pub factions: Vec<DocRecord>,
    pub territories: Vec<DocRecord>,
    pub incidents: Vec<DocRecord>,
    /// 캐릭터별 개인 상태 (D-185: 월드 공유 상태는 `state`, 개인 상태는 여기). 옛 저장본에는 없어 비어 있다.
    pub characters: Vec<CharacterRecord>,
}

/// 캐릭터 한 명의 기록에 남은 이벤트 하나. 순번은 캐릭터마다 따로 이어진다 (월드 사건은 캐릭터마다 한 줄씩 있다).
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterEvent {
    pub character_id: u64,
    pub event: WorldEvent,
}

/// 캐릭터 한 명의 개인 상태 문서. 소유는 `CharacterRegistry` 가 따로 쥐어 상태를 다시 저장해도 소유가 지워지거나 바뀌지 않는다.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterRecord {
    pub character_id: u64,
    /// 문서의 모양은 엔진이 정한다.
    pub doc: Value,
    /// 소유 계정. **새 행을 만들 때만** 쓴다 (가입이 계정과 캐릭터를 한 트랜잭션으로 남긴다). 있는 행의 소유는 바꾸지 않는다:
    /// 소유는 `CharacterRegistry` 만 바꾼다. 읽을 때는 항상 `None` (소유는 `CharacterRegistry::characters`).
    pub owner: Option<AccountId>,
}

/// 캐릭터의 소유 현황. `owner` 가 `None` 이면 계정 도입 전부터 있던 소유 없는 캐릭터다 (D-184).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterOwnership {
    pub character_id: u64,
    pub owner: Option<AccountId>,
}

/// `CharacterRegistry::assign_owner` 의 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOutcome {
    /// 소유 없던 캐릭터를 방금 묶었다.
    Assigned,
    /// 이미 같은 계정의 것이다 (되풀이해도 같은 결과).
    AlreadyOwned,
    /// 다른 계정의 것이라 바꾸지 않았다.
    OwnedByOther,
    /// 이 월드에 없는 캐릭터다.
    NoSuchCharacter,
}

impl AssignOutcome {
    /// 감사 기록에 남기는 결과 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            AssignOutcome::Assigned => "assigned",
            AssignOutcome::AlreadyOwned => "already_owned",
            AssignOutcome::OwnedByOther => "owned_by_other",
            AssignOutcome::NoSuchCharacter => "no_such_character",
        }
    }
}

/// 관리자 조작 감사 기록 한 줄 (지우지 않는다). 토큰 같은 비밀은 담지 않는다.
#[derive(Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub id: u64,
    pub at_ms: u64,
    /// 조작 이름 (예: `claim_character`).
    pub action: String,
    /// 조작 대상 (예: 계정 ID).
    pub subject: String,
    /// 조작 인자와 결과.
    pub detail: Value,
}

/// 키로 찾는 상태 문서 한 건 (세력·영토·사건). 목록 순서는 `ordinal` 이 지킨다.
#[derive(Debug, Clone, PartialEq)]
pub struct DocRecord {
    pub key: String,
    /// 사건 상태처럼 인덱스로 찾을 짧은 표식 (없으면 빈 문자열).
    pub tag: String,
    pub doc: Value,
}

/// 예약 작업 한 건. `(due, ordinal)` 순서로 처리한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRecord {
    pub ordinal: u64,
    /// 만기 게임 시각(게임 초).
    pub due: u64,
    pub kind: String,
    /// 개인 작업의 캐릭터 (월드 공유 작업·옛 저장본은 `None`).
    pub owner: Option<u64>,
}

/// 배회 개체의 생존 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoamerRecord {
    pub roamer_id: u32,
    /// 쓰러져 사라졌다면 재생 게임 시각.
    pub respawn_at: Option<u64>,
}

/// 전투 기록의 메타데이터 (본문·seed_log 제외). 목록과 소유 확인에 쓴다 (SRV-151).
#[derive(Debug, Clone, PartialEq)]
pub struct BattleRecordMeta {
    pub battle_id: u64,
    pub character_id: u64,
    /// 전투가 끝난 실시간 (유닉스 밀리초).
    pub ended_at_ms: i64,
    pub rule_version: u32,
    pub protocol_version: u32,
    pub format_version: u32,
    pub units: u32,
    pub ticks: u32,
    /// 전투 결과 문서 (모양은 엔진이 정한다).
    pub result: Value,
    pub summary: String,
    /// 보호 슬롯 대상인가 (보스·던전 보스 방·대규모).
    pub highlight: bool,
    /// 전투가 벌어진 곳 문서. 모르면 `None`.
    pub place: Option<Value>,
    pub size_bytes: u64,
}

/// 저장할 전투 기록: 메타데이터 + 압축 본문 + 서버 전용 seed_log. `size_bytes` 는 `payload` 길이로 정한다.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleRecord {
    pub meta: BattleRecordMeta,
    pub payload: Vec<u8>,
    /// 시드·명령 로그 (서버 전용, D-095 C): 재생 API 와 클라이언트에는 내리지 않는다.
    pub seed_log: Vec<u8>,
}

/// 캐릭터당 보관 한도. 일반 기록과 보호 슬롯(`highlight`)은 따로 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionLimits {
    pub normal: u32,
    pub protected: u32,
}

/// NPC 하나의 기억 저장본 (SRV-349): 요약과 마지막으로 센 대화 ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcMemoryRecord {
    pub npc_id: String,
    pub talks: u32,
    pub notes: Vec<String>,
    /// 마지막으로 대화 횟수에 센 대화 ID.
    pub counted: Option<String>,
}
