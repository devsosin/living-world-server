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
}

impl ErrorCode {
    /// 이 코드가 돌려줄 HTTP 상태 코드.
    pub fn http_status(self) -> u16 {
        match self {
            ErrorCode::StaleStateVersion | ErrorCode::BattleEnded => 409,
            ErrorCode::TargetNotFound | ErrorCode::BattleNotFound => 404,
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
            | ErrorCode::EventNotActive => 422,
        }
    }
}
