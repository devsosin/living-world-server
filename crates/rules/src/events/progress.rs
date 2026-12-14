//! 기여 → 진행 점수. 점수 = 양 × 템플릿 가중치. 해결 판정은 `settle` 이 한다.

use living_world_domain::EntityId;
use living_world_domain::event::{
    ContributionKind, EventContribution, EventState, EventTemplate, WorldEvent,
};
use living_world_domain::time::GameTime;

use super::errors::EventError;

/// 진행 중이고 시한 안인 사건에 기여를 기록하고 진행 점수를 올린다.
///
/// # Errors
/// 진행 중이 아님, 시한 경과, 받지 않는 기여 종류, 양 0.
pub fn contribute(
    event: &mut WorldEvent,
    template: &EventTemplate,
    contributor: EntityId,
    kind: ContributionKind,
    amount: u32,
    now: GameTime,
) -> Result<EventContribution, EventError> {
    if event.state != EventState::Active {
        return Err(EventError::NotActive(event.state));
    }
    if now >= event.deadline {
        return Err(EventError::PastDeadline);
    }
    if amount == 0 {
        return Err(EventError::ZeroAmount);
    }
    let weight = match kind {
        ContributionKind::Supply => template.weights.supply,
        ContributionKind::Scout => template.weights.scout,
        ContributionKind::Hunt => template.weights.hunt,
    };
    if weight == 0 {
        return Err(EventError::NotAccepted(kind));
    }
    let points = amount.saturating_mul(weight);
    event.progress = event.progress.saturating_add(points);
    let contribution = EventContribution {
        contributor,
        kind,
        amount,
        points,
        at: now,
    };
    event.contributions.push(contribution.clone());
    Ok(contribution)
}
