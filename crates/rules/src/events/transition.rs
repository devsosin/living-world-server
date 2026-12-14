//! 상태기계: proposed → active → resolved / expired / cancelled. 끝난 사건은 다시 바뀌지 않는다(한 번만 종결).

use living_world_domain::event::{
    DeadlineRule, EventOutcome, EventState, EventTemplate, WorldEvent,
};
use living_world_domain::ids::{EventId, EventTemplateId, FactionId, RegionId};
use living_world_domain::time::GameTime;

use super::chain::{ConflictResult, conflict_result};
use super::errors::EventError;

const SECONDS_PER_HOUR: u64 = 3600;

/// 종결 결과: 상태는 이미 바뀌었고, 국경전이면 분기 결과가 따라온다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closing {
    pub outcome: EventOutcome,
    pub conflict: Option<ConflictResult>,
}

/// 템플릿에서 제안(proposed) 사건을 만든다. 시한은 `now` + 템플릿 기간이다.
pub fn open(
    template: &EventTemplate,
    id: EventId,
    region: RegionId,
    factions: Vec<FactionId>,
    now: GameTime,
    cause: Option<EventId>,
    escalation: u8,
) -> WorldEvent {
    WorldEvent {
        id,
        template: EventTemplateId::new(template.id),
        state: EventState::Proposed,
        outcome: None,
        region,
        factions,
        created_at: now,
        deadline: GameTime(now.0 + template.duration_hours * SECONDS_PER_HOUR),
        progress: 0,
        goal: template.goal,
        escalation,
        cause,
        contributions: Vec::new(),
        closed_at: None,
    }
}

/// 제안 → 진행.
///
/// # Errors
/// proposed 가 아니면 `InvalidTransition`.
pub fn activate(event: &mut WorldEvent) -> Result<(), EventError> {
    if event.state != EventState::Proposed {
        return Err(EventError::InvalidTransition(event.state));
    }
    event.state = EventState::Active;
    Ok(())
}

/// 취소: 전제가 사라졌거나 검증을 못 넘은 사건(proposed·active)을 거둔다. 기한 만료(expired)와 달리 결과가 없다.
///
/// # Errors
/// 이미 끝난 사건이면 `InvalidTransition`.
pub fn cancel(event: &mut WorldEvent, now: GameTime) -> Result<(), EventError> {
    if event.state.is_terminal() {
        return Err(EventError::InvalidTransition(event.state));
    }
    event.state = EventState::Cancelled;
    event.closed_at = Some(now);
    Ok(())
}

/// 해결 조건·기한을 보고 필요하면 종결한다. 아직이면 `Ok(None)`.
/// 점수를 채우면 resolved+success. 기한이 지났는데 못 채우면 템플릿 규칙대로 expired 또는 resolved+failure,
/// 국경전이면 진행도와 앞 단계 악화로 방어 성공·휴전·점령으로 가른다.
///
/// # Errors
/// 진행 중(active)이 아니면 `NotActive`.
pub fn settle(
    event: &mut WorldEvent,
    template: &EventTemplate,
    now: GameTime,
) -> Result<Option<Closing>, EventError> {
    if event.state != EventState::Active {
        return Err(EventError::NotActive(event.state));
    }
    let closing = if event.progress >= event.goal {
        Closing {
            outcome: EventOutcome::Success,
            conflict: template.is_conflict.then_some(ConflictResult::DefenseHeld),
        }
    } else if now >= event.deadline {
        if template.is_conflict {
            let result = conflict_result(event);
            let outcome = match result {
                ConflictResult::Truce => EventOutcome::Expired,
                _ => EventOutcome::Failure,
            };
            Closing {
                outcome,
                conflict: Some(result),
            }
        } else {
            let outcome = match template.on_deadline {
                DeadlineRule::Expire => EventOutcome::Expired,
                DeadlineRule::Fail => EventOutcome::Failure,
            };
            Closing {
                outcome,
                conflict: None,
            }
        }
    } else {
        return Ok(None);
    };
    event.state = match closing.outcome {
        EventOutcome::Expired => EventState::Expired,
        _ => EventState::Resolved,
    };
    event.outcome = Some(closing.outcome);
    event.closed_at = Some(now);
    Ok(Some(closing))
}
