//! `contribute_event`: 플레이어가 사건 지역에서 보급·정찰로 사건에 기여한다 (토벌은 전투 승리가 기록한다).
//! 상태 변경은 사건 이벤트가 확정하므로 일반 행동의 위치 변경 경로(`Change`)를 거치지 않는다.

use living_world_domain::event::ContributionKind as DomainKind;
use living_world_domain::ids::EventId;
use living_world_protocol::{
    ActionAccepted, ActionJobId, ActionRequest, ContributionKind, ErrorCode,
};

use super::change::Rejection;
use super::view;
use crate::clock::ClockReading;
use crate::world::faction::{ContributeError, contribute_event};
use crate::world::types::WorldState;

/// 기여를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    let id = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(사건 ID)가 필요하다"))?;
    let kind = request.kind.map(|kind| match kind {
        ContributionKind::Supply => DomainKind::Supply,
        ContributionKind::Scout => DomainKind::Scout,
    });
    contribute_event(
        state,
        now.game_time,
        &EventId::new(id),
        kind,
        request.amount,
    )
    .map_err(|error| rejection(&error))?;
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

fn rejection(error: &ContributeError) -> Rejection {
    let code = match error {
        ContributeError::UnknownEvent => ErrorCode::TargetNotFound,
        ContributeError::NotActive => ErrorCode::EventNotActive,
        _ => ErrorCode::InvalidAction,
    };
    Rejection::new(code, error.to_string())
}
