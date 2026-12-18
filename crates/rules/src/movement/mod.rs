//! 이동 규칙: 지형 길찾기·이동 시간(`pathing`), 계획, 경로 위 진행 지점, 취소 정지 지점, 이동 중 조우 판정(10분 주기).
//! 시각과 난수는 모두 인자로 받는다 (시계·작업 큐 연결은 server#14).

mod cancel;
mod checkpoint;
mod constants;
mod continuation;
mod cooldown;
mod encounter;
mod errors;
mod hazard;
mod locate;
mod party;
mod pathing;
mod plan;
mod resume;
mod timeline;
mod travel;

pub use cancel::{CancelOutcome, cancel};
pub use checkpoint::{Checkpoint, arrival_checkpoint, next_checkpoint};
pub use constants::{
    ENCOUNTER_COOLDOWN_MINUTES, ENCOUNTER_PERCENT_PER_DANGER, MAX_DANGER, UNSTABLE_DANGER_BONUS,
    UNSTABLE_STABILITY,
};
pub use continuation::{
    AfterBattle, Ending, PauseReason, RESUME_MIN_HP_PERCENT, ResumeMove, after_battle, is_low_hp,
};
pub use cooldown::{cooldown_until, in_cooldown};
pub use encounter::{roll_encounter, roll_encounter_with};
pub use errors::MoveError;
pub use hazard::{
    DangerBonus, danger_at, effective_danger, effective_danger_at, encounter_table_at, region_bonus,
};
pub use locate::resting_point;
pub use party::{PartyPlan, plan_party_move, slowest};
pub use pathing::{
    BASE_ROAD_SPEED_KMH, ModeProfile, MovementMode, PathError, PathSample, ROAD_MULTIPLIER,
    RUN_SPEED_FACTOR, TravelPath, TravelSegment, find_path, find_path_with, road_route_at,
    road_seconds, route_path, route_seconds,
};
pub use plan::{plan_free_move, plan_move, plan_redirect};
pub use resume::{Stop, resume_options};
pub use timeline::ModeChange;
pub use travel::{Travel, TravelKind};

#[cfg(test)]
mod tests;
