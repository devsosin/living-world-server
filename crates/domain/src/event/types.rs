//! 사건 값: 상태·결과·기여·사건 본체.

use serde::{Deserialize, Serialize};

use crate::EntityId;
use crate::ids::{EventId, EventTemplateId, FactionId, RegionId};
use crate::time::GameTime;

/// 사건 상태: proposed → active → resolved / expired / cancelled. 끝난 상태에서는 더 바뀌지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventState {
    Proposed,
    Active,
    Resolved,
    Expired,
    Cancelled,
}

impl EventState {
    /// 더 바뀌지 않는 끝 상태인지.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            EventState::Resolved | EventState::Expired | EventState::Cancelled
        )
    }
}

/// 사건이 어떻게 끝났는지 (`world_event_resolved` 의 outcome 과 같은 세 값).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventOutcome {
    /// 해결 조건을 채웠다.
    Success,
    /// 기한이 지나 실패로 굳었다 (피해가 확정되는 사건).
    Failure,
    /// 기한이 지나 흐지부지 끝났다.
    Expired,
}

/// 기여 종류. 토벌은 사건 지역에서 전투를 이긴 것으로 기록된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionKind {
    /// 보급: 식량을 낸다.
    Supply,
    /// 정찰: 사건 지역을 살핀다.
    Scout,
    /// 토벌: 사건 지역에서 조우한 전투 승리.
    Hunt,
}

/// 기여 한 건.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventContribution {
    pub contributor: EntityId,
    pub kind: ContributionKind,
    /// 낸 양 (보급은 식량, 정찰·토벌은 횟수).
    pub amount: u32,
    /// 진행도에 더해진 점수.
    pub points: u32,
    pub at: GameTime,
}

/// 세계 사건 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEvent {
    pub id: EventId,
    pub template: EventTemplateId,
    pub state: EventState,
    /// 끝난 사건이면 결과.
    pub outcome: Option<EventOutcome>,
    pub region: RegionId,
    pub factions: Vec<FactionId>,
    pub created_at: GameTime,
    /// 해결 시한 (게임 시각).
    pub deadline: GameTime,
    /// 모인 진행 점수.
    pub progress: u32,
    /// 해결에 필요한 점수.
    pub goal: u32,
    /// 연쇄에서 앞 단계가 막지 못한 횟수 (마지막 국경전 결과에 반영된다).
    pub escalation: u8,
    /// 이 사건을 낳은 앞 사건.
    pub cause: Option<EventId>,
    pub contributions: Vec<EventContribution>,
    /// 끝난 게임 시각.
    pub closed_at: Option<GameTime>,
}

impl WorldEvent {
    /// 진행도 0~1.
    pub fn progress_ratio(&self) -> f64 {
        if self.goal == 0 {
            return 1.0;
        }
        (f64::from(self.progress) / f64::from(self.goal)).min(1.0)
    }

    /// 이 개체가 낸 점수 합.
    pub fn contributed_by(&self, who: EntityId) -> u32 {
        self.contributions
            .iter()
            .filter(|c| c.contributor == who)
            .map(|c| c.amount)
            .sum()
    }
}
