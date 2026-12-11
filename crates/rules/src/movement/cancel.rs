//! `cancel_move`: 경로 위 현재 보간 지점에서 정지한다.

use living_world_domain::time::GameTime;

use super::errors::MoveError;
use super::progress::point_after;
use super::types::{CancelOutcome, MovePlan};

/// 이동을 취소했을 때의 정지 지점. 도착 시각이 지났다면 취소할 수 없다.
///
/// # Errors
/// 도착 시각 이후면 `MoveError::AlreadyArrived`.
pub fn cancel(plan: &MovePlan, now: GameTime) -> Result<CancelOutcome, MoveError> {
    let elapsed_seconds = now.seconds_since(plan.departed_at);
    let stopped = point_after(plan, elapsed_seconds);
    if stopped.arrived {
        return Err(MoveError::AlreadyArrived);
    }
    Ok(CancelOutcome {
        route: plan.route.clone(),
        from: plan.from.clone(),
        to: plan.to.clone(),
        elapsed_seconds,
        stopped,
    })
}
