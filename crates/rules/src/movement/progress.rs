//! 경로 위 진행 지점 계산.

use living_world_domain::time::GameTime;

use super::types::{MovePlan, RoutePoint};

/// `now` 시점의 경로 위 진행 지점. 출발 전이면 출발점, 도착 시각 이후면 도착점.
pub fn position_at(plan: &MovePlan, now: GameTime) -> RoutePoint {
    let elapsed = now.seconds_since(plan.departed_at);
    point_after(plan, elapsed)
}

/// 출발 후 `elapsed_seconds` 만큼 흐른 지점.
pub(super) fn point_after(plan: &MovePlan, elapsed_seconds: u64) -> RoutePoint {
    let total = plan.duration_seconds();
    let fraction = (elapsed_seconds as f64 / total as f64).clamp(0.0, 1.0);
    RoutePoint {
        fraction,
        point: plan.from_point.lerp(plan.to_point, fraction),
        arrived: elapsed_seconds >= total,
    }
}
