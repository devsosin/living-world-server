//! 전투 프레임의 행동 후보: 버튼 하나의 종류·대상·활성 여부 (클라이언트 `candidates.ts` 와 같은 모양).

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;

/// 후보의 종류. 직접 이동·자동 복귀는 항상 가능해 싣지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateAction {
    UseSkill,
    Tame,
}

/// 후보 하나. 비활성이면 `reason` 에 입력이 거부될 때와 같은 오류 코드가 실린다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleActionCandidate {
    pub action_id: CandidateAction,
    /// `use_skill` 일 때만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<String>,
    /// 대상이 필요한 후보만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<EntityId>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ErrorCode>,
}
