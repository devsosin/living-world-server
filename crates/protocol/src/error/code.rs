//! 오류 코드와 HTTP 상태 대응.

use serde::{Deserialize, Serialize};

/// 거절 사유. JSON 값은 `SCREAMING_SNAKE_CASE` (`STALE_STATE_VERSION` 등).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// `expected_state_version` 불일치 (409). 클라이언트는 최신 스냅샷으로 다시 그린다.
    StaleStateVersion,
    /// 같은 멱등 키로 다른 요청 (422).
    IdempotencyKeyConflict,
    /// 행동이 지금 상태에서 성립하지 않음 (422).
    InvalidAction,
    /// 인접하지 않은 장소로 이동 (422).
    NotAdjacent,
    /// 이미 이동 중 (422).
    AlreadyMoving,
    /// 이동 중이 아님 (422).
    NotMoving,
    /// 부대 슬롯이 가득 참 (422).
    SquadFull,
    /// 대상(장소·유닛·조우)이 없음 (404).
    TargetNotFound,
    /// 전투를 찾을 수 없음 (404).
    BattleNotFound,
    /// 목표가 스킬·테이밍 사거리 밖 (422).
    OutOfRange,
    /// 스킬·테이밍이 재사용 대기 중 (422).
    OnCooldown,
    /// MP 부족 (422).
    NotEnoughMp,
    /// 플레이어 캐릭터가 아닌 유닛을 직접 조작하려 함 (422).
    NotPlayerUnit,
    /// 포획할 수 없는 종을 테이밍하려 함 (422).
    NotTameable,
    /// 목적지에 갈 수 없음: 물·산지로 고립됐거나 설 수 없는 지점 (422).
    Unreachable,
    /// 이미 끝난 전투 (409).
    BattleEnded,
    /// 활성 상태가 아닌 사건에 기여하려 함 (422, 가설).
    EventNotActive,
    /// 가방에 빈 칸이 없음 (422).
    BagFull,
    /// 가방에 그 아이템이 없음 (404).
    ItemNotFound,
    /// 장비 착용 레벨 미달 (422).
    LevelTooLow,
    /// 장비 칸이 맞지 않음 (422).
    SlotMismatch,
    /// 금화 부족 (422).
    NotEnoughGold,
    /// 유닛 승급 조건(승전·근속·주특기·사기·체불 이력·보스 동행)을 채우지 못함 (422). 조건별 진행은 스냅샷 `army.units[].job.next`.
    PromoteConditionUnmet,
    /// 상점이 있는 정착지에 있지 않음 (422).
    NotAtShop,
    /// 주점이 있는 정착지에 있지 않음 (422).
    NotAtTavern,
    /// 그 NPC 가 지금 장소에 없음 (422).
    NotAtNpc,
    /// 조사할 흔적이 없거나 체인에 속하지 않음 (422).
    NothingToInvestigate,
    /// 던전 재입장 쿨다운 (422).
    DungeonCooldown,
    /// 이미 던전 중 (422).
    AlreadyInDungeon,
    /// 던전 중이 아님 (422).
    NotInDungeon,
    /// 지금 고를 수 없는 방 (422).
    RoomNotAvailable,
    /// 시작 무기를 이미 골랐음 (422, D-029 정정).
    StartingWeaponAlreadyChosen,
    /// 스킬 사용 스탯 요건 미달 (422). 메시지에 필요한 스탯 값을 담는다 (D-039).
    SkillRequirementNotMet,
    /// 무기 기술인데 그 계열 무기를 들고 있지 않음 (422).
    SkillWeaponRequired,
    /// 전직 요건 미충족 (422).
    ClassRequirementNotMet,
    /// 전투 중이라 할 수 없는 행동 (422, 스탯 배분 등).
    InBattle,
    /// 다른 전투가 이미 잠근 개체라 다가가거나 싸울 수 없다 (422, D-190). 최신 행동 목록을 함께 준다.
    EncounterLocked,
    /// 배분할 미배분 스탯 포인트가 모자라거나 수량이 0 (422).
    NoUnspentPoints,
    /// 세션이 가리키는 캐릭터가 아닌 다른 캐릭터를 건드리려 함 (403, D-185).
    Forbidden,
    /// 파티 정원이 찼다 (422).
    PartyFull,
    /// 이미 파티에 속해 있다 (422).
    AlreadyInParty,
    /// 초대가 만료됐다 (422).
    InviteExpired,
    /// 파티장만 할 수 있다 (403).
    NotPartyLeader,
    /// 같은 캐릭터로 새 연결이 열려 이 연결이 닫혔다 (WebSocket 전용, D-183). HTTP 로 나가지는 않지만 상태 코드는 409 로 맞춘다.
    SessionReplaced,
    /// 월드 정원(`WORLD_MAX_PLAYERS`)이 찼다 (422, D-184).
    WorldFull,
    /// 가입이 닫혀 있다 (`WORLD_SIGNUP_OPEN` 꺼짐, 422, D-184).
    SignupClosed,
    /// 세션이 없거나 올바르지 않거나 만료됐다, 또는 복구 코드가 틀렸다 (401, D-182). 어느 쪽인지는 알려 주지 않는다.
    Unauthenticated,
    /// 같은 곳에서 너무 자주 시도했다 (429): 계정 생성·복구 시도 제한.
    RateLimited,
    /// 채널의 속도 제한(10초에 5건)을 넘었다 (429, D-192). 잠시 뒤 다시 보낸다.
    ChatRateLimited,
    /// 운영자가 채팅을 막았다 (음소거·정지, 403, D-193). 메시지에 풀리는 시각이 있다.
    ChatMuted,
    /// 글을 보낼 수 없다: 빈 글·200자 초과·읽기 전용 채널·파티 없음·내가 받지 않은 글 신고 (422).
    ChatInvalid,
    /// 운영자가 월드를 일시정지했다: 새 행동·채팅은 받지 않는다 (422, D-194). 진행 중인 전투 입력과 읽기는 허용한다.
    WorldPaused,
}

impl ErrorCode {
    /// 이 코드가 돌려줄 HTTP 상태 코드.
    pub fn http_status(self) -> u16 {
        match self {
            ErrorCode::Unauthenticated => 401,
            ErrorCode::Forbidden | ErrorCode::NotPartyLeader | ErrorCode::ChatMuted => 403,
            ErrorCode::RateLimited | ErrorCode::ChatRateLimited => 429,
            ErrorCode::StaleStateVersion | ErrorCode::BattleEnded | ErrorCode::SessionReplaced => {
                409
            }
            ErrorCode::TargetNotFound | ErrorCode::BattleNotFound | ErrorCode::ItemNotFound => 404,
            ErrorCode::IdempotencyKeyConflict
            | ErrorCode::InvalidAction
            | ErrorCode::NotAdjacent
            | ErrorCode::AlreadyMoving
            | ErrorCode::NotMoving
            | ErrorCode::SquadFull
            | ErrorCode::OutOfRange
            | ErrorCode::OnCooldown
            | ErrorCode::NotEnoughMp
            | ErrorCode::NotPlayerUnit
            | ErrorCode::NotTameable
            | ErrorCode::Unreachable
            | ErrorCode::EventNotActive
            | ErrorCode::BagFull
            | ErrorCode::LevelTooLow
            | ErrorCode::SlotMismatch
            | ErrorCode::NotEnoughGold
            | ErrorCode::PromoteConditionUnmet
            | ErrorCode::NotAtShop
            | ErrorCode::NotAtTavern
            | ErrorCode::NotAtNpc
            | ErrorCode::NothingToInvestigate
            | ErrorCode::DungeonCooldown
            | ErrorCode::AlreadyInDungeon
            | ErrorCode::NotInDungeon
            | ErrorCode::RoomNotAvailable
            | ErrorCode::StartingWeaponAlreadyChosen
            | ErrorCode::SkillRequirementNotMet
            | ErrorCode::SkillWeaponRequired
            | ErrorCode::ClassRequirementNotMet
            | ErrorCode::InBattle
            | ErrorCode::PartyFull
            | ErrorCode::AlreadyInParty
            | ErrorCode::InviteExpired
            | ErrorCode::WorldFull
            | ErrorCode::SignupClosed
            | ErrorCode::ChatInvalid
            | ErrorCode::WorldPaused
            | ErrorCode::EncounterLocked
            | ErrorCode::NoUnspentPoints => 422,
        }
    }
}
