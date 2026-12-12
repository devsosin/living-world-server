//! 이동 행동: `rules::movement` 로 검증해 적용할 변경을 만든다 (상태는 건드리지 않는다).

use living_world_domain::ids::LocationId;
use living_world_domain::time::GameTime;
use living_world_protocol::{ActionRequest, ErrorCode, EventBody};
use living_world_rules::movement::{self, MoveError};
use living_world_rules::state::Engagement;

use super::change::{Change, JobEffect, Rejection};
use super::{text, view};
use crate::world::types::WorldState;

impl From<&MoveError> for Rejection {
    fn from(error: &MoveError) -> Rejection {
        Rejection::new(ErrorCode::from(error), error.to_string())
    }
}

/// `move_to_location`: 인접 장소로 출발한다. 도착 확정은 예약 작업(`settle`)이 한다.
pub(super) fn move_to(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let target = request
        .target_id
        .as_deref()
        .map(LocationId::new)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(장소)가 필요하다"))?;
    let plan = movement::plan_move(&state.map, &state.character, Engagement::Free, &target, now)
        .map_err(|error| Rejection::from(&error))?;
    let text = text::move_started(
        &view::place_name(state, &plan.from),
        &view::place_name(state, &plan.to),
    );
    Ok(Change {
        position: plan.position(),
        body: EventBody::MoveStarted {
            route: Some(plan.route.clone()),
            from: Some(plan.from.clone()),
            to: Some(plan.to.clone()),
            path: None,
            started_at_seconds: plan.departed_at,
            arrives_at_seconds: plan.arrives_at,
        },
        text,
        timing: Some((plan.departed_at, plan.arrives_at)),
        job: JobEffect::ScheduleArrival(plan.arrives_at),
    })
}

/// `cancel_move`: 지금 보간 지점에서 경로 위에 멈춘다 (`StoppedOnRoute`).
pub(super) fn cancel_move(state: &WorldState, now: GameTime) -> Result<Change, Rejection> {
    let plan = movement::current_move(&state.map, &state.character.position)
        .map_err(|error| Rejection::from(&error))?;
    let outcome = movement::cancel(&plan, now).map_err(|error| Rejection::from(&error))?;
    let text = text::move_stopped(
        &view::place_name(state, &plan.from),
        &view::place_name(state, &plan.to),
    );
    let position = outcome.position();
    Ok(Change {
        position: position.clone(),
        body: EventBody::MoveCancelled {
            position: Some(position),
            point: None,
        },
        text,
        timing: None,
        job: JobEffect::CancelArrival,
    })
}
