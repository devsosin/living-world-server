//! 월드 사건 요약과 플레이어 기여.

use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use super::ids::WorldEventId;

/// 사건 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEventState {
    Proposed,
    Active,
    Resolved,
    Expired,
    Cancelled,
}

/// 사건이 어떻게 끝났는지 (`world_event_resolved`). 값은 가설이며 클라이언트는 모르는 값을 무시한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEventOutcome {
    Success,
    Failure,
    Expired,
}

/// 기여 종류. 토벌은 행동이 아니라 사건 지역의 전투 승리로 기록된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionKind {
    Supply,
    Scout,
}

/// 이 플레이어가 지금까지 사건에 기여한 양.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributionView {
    pub amount: u32,
}

/// 사건 요약 (스냅샷 `world.events[]` 와 사건 이벤트가 같은 모양을 쓴다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldEventSummary {
    pub id: WorldEventId,
    pub template: String,
    pub state: WorldEventState,
    pub region_id: RegionId,
    pub factions: Vec<FactionId>,
    pub title: String,
    pub deadline_game_seconds: GameTime,
    /// 진행도 0~1.
    pub progress: f64,
    /// 기여가 없으면 `null`.
    pub my_contribution: Option<ContributionView>,
}
