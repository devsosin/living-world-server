//! 전투 입력 응답.

use serde::{Deserialize, Serialize};

use super::id::BattleId;
use crate::error::ApiError;

/// 수락 응답: 서버가 입력을 적용한 틱(명령 로그에도 이 틱으로 남는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleActionAccepted {
    pub battle_id: BattleId,
    pub applied_tick: u32,
}

/// `status` 로 구분한다. 거절은 [`ApiError`] (`BATTLE_NOT_FOUND`, `OUT_OF_RANGE` 등).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BattleActionResponse {
    Accepted(BattleActionAccepted),
    Rejected(ApiError),
}
