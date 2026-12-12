//! 행동 요청 본문.

use serde::{Deserialize, Serialize};

use super::id::ActionId;
use crate::version::{IdempotencyKey, StateVersion};

/// `POST /worlds/{world_id}/actions` 본문.
///
/// 같은 키·같은 요청은 첫 응답을 그대로 받고, 같은 키·다른 요청은 422 로 거절된다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRequest {
    pub action_id: ActionId,
    /// 행동이 대상을 쓰지 않으면 생략한다 (의미는 [`ActionId`] 참고).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    /// `replace_unit` 만 쓴다: 방생해 자리를 내줄 부대 유닛의 개체 ID(문자열).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace_target_id: Option<String>,
    pub expected_state_version: StateVersion,
    pub idempotency_key: IdempotencyKey,
}
