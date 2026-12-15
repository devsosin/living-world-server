//! 전투 프레임의 행동 후보: 스킬(포획) 하나당 하나. 활성 여부와 쓸 수 있는 대상 (클라이언트 `candidates.ts` 와 같은 모양).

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

/// 스킬(또는 포획) 하나의 후보. 적마다 따로 싣지 않고 `targets` 에 지금 쓸 수 있는 적만 모은다.
/// 비활성이면 `reason` 에 입력이 거부될 때와 같은 오류 코드가 실린다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleActionCandidate {
    pub action_id: CandidateAction,
    /// `use_skill` 일 때만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<String>,
    /// 지금 쓸 수 있는 대상. 대상이 필요한 후보만, 쓸 수 있는 적이 없으면 비어 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<EntityId>,
    /// 대상이 필요하면 쓸 수 있는 적이 하나라도 있을 때 true. 활성인데 `targets` 가 비면 대상 없는 스킬이다.
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ErrorCode>,
}
