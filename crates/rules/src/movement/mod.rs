//! 이동 규칙: 지형 길찾기·이동 시간(`pathing`), 계획, 경로 위 진행 지점, 취소 정지 지점, 이동 중 조우 판정(10분 주기).
//! 시각과 난수는 모두 인자로 받는다 (시계·작업 큐 연결은 server#14).

mod cancel;
mod checkpoint;
mod constants;
mod encounter;
mod errors;
mod pathing;
mod plan;
mod progress;
mod resume;
mod types;

pub use cancel::cancel;
pub use checkpoint::{Checkpoint, arrival_checkpoint, next_checkpoint};
pub use encounter::roll_encounter;
pub use errors::MoveError;
pub use pathing::{
    BASE_ROAD_SPEED_KMH, ModeProfile, MovementMode, PathError, PathSample, ROAD_MULTIPLIER,
    TravelPath, TravelSegment, find_path, find_path_with,
};
pub use plan::{current_move, plan_move};
pub use progress::position_at;
pub use resume::{Stop, resume_options};
pub use types::{CancelOutcome, MovePlan, RoutePoint};

#[cfg(test)]
mod tests;
