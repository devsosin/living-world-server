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
}

impl ErrorCode {
    /// 이 코드가 돌려줄 HTTP 상태 코드.
    pub fn http_status(self) -> u16 {
        match self {
            ErrorCode::StaleStateVersion => 409,
            ErrorCode::TargetNotFound => 404,
            ErrorCode::IdempotencyKeyConflict
            | ErrorCode::InvalidAction
            | ErrorCode::NotAdjacent
            | ErrorCode::AlreadyMoving
            | ErrorCode::NotMoving
            | ErrorCode::SquadFull => 422,
        }
    }
}
