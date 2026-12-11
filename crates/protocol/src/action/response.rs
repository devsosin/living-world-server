//! 행동 응답: 수락 또는 거절.

use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use super::id::ActionId;
use crate::error::ApiError;
use crate::version::StateVersion;

/// 행동 작업 ID (예: `job_301`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActionJobId(pub String);

/// 수락 응답. 즉시 끝나는 행동은 게임 시각이 `null`, `real_duration_seconds` 가 0 이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionAccepted {
    pub action_job_id: ActionJobId,
    pub game_start_seconds: Option<GameTime>,
    pub game_end_seconds: Option<GameTime>,
    /// 실제 걸리는 시간(초). 게임 시간이 아니다.
    pub real_duration_seconds: u64,
    pub state_version: StateVersion,
    pub available_actions: Vec<ActionId>,
}

/// 행동 응답 본문: `status` 로 구분한다 (`accepted` 는 200, `rejected` 는 409/422/404).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ActionResponse {
    Accepted(ActionAccepted),
    Rejected(ApiError),
}
