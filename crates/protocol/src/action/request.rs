//! 행동 요청 본문.

use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use super::id::ActionId;
use crate::path::MoveMode;
use crate::version::{IdempotencyKey, StateVersion};
use crate::world::ContributionKind;

/// `POST /worlds/{world_id}/actions` 본문.
///
/// 같은 키·같은 요청은 첫 응답을 그대로 받고, 같은 키·다른 요청은 422 로 거절된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionRequest {
    pub action_id: ActionId,
    /// 행동이 대상을 쓰지 않으면 생략한다 (의미는 [`ActionId`] 참고).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    /// `replace_unit` 만 쓴다: 방생해 자리를 내줄 부대 유닛의 개체 ID(문자열).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace_target_id: Option<String>,
    /// `move_to_point` 만 쓴다: 목적지 좌표.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<MapPoint>,
    /// `move_to_point`·`move_to_location`·`approach_nearby` 의 이동 수단(생략하면 `walk`), `set_move_mode` 의 바꿀 수단(필수).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<MoveMode>,
    /// `contribute_event` 만 쓴다: 기여 종류. 생략하면 서버가 사건 템플릿 기본값을 쓴다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ContributionKind>,
    /// `contribute_event` 만 쓴다: 기여량.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<u32>,
    /// 이동 명령(`move_to_location`·`move_to_point`)만 쓴다: 전투 뒤 같은 이동을 자동으로 이어 갈지. 생략하면 `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continue_after_battle: Option<bool>,
    pub expected_state_version: StateVersion,
    pub idempotency_key: IdempotencyKey,
}
