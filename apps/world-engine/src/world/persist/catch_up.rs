//! 오프라인 따라잡기 계획 (D-009): 꺼져 있던 실제 시간을 게임 시간으로 바꾸고 상한을 건다. 순수 계산이다.

use living_world_domain::time::GameTime;

use super::start::SavedClock;
use crate::world::constants::CATCH_UP_CAP_GAME_SECONDS;

/// 재시작 때 시계가 시작할 시각과 그 근거.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatchUpPlan {
    /// 시계가 시작할 게임 시각 (저장 시각 + 따라잡을 게임 시간).
    pub start: GameTime,
    /// 꺼져 있던 실제 시간 (밀리초).
    pub offline_real_ms: u64,
    /// 실제로 따라잡는 게임 시간 (게임 초, 상한 적용 후).
    pub game_seconds: u64,
    /// 상한에 걸렸는가 (더 오래 꺼져 있었다).
    pub capped: bool,
}

/// 저장본의 시계와 지금(Unix 밀리초)·현재 배율로 따라잡기 계획을 만든다. 전투 중 멈춘 시계로 저장됐으면 따라잡지 않는다.
pub fn plan(saved: SavedClock, now_ms: u64, time_scale: f64) -> CatchUpPlan {
    let offline_real_ms = now_ms.saturating_sub(saved.saved_at_ms);
    let cap = CATCH_UP_CAP_GAME_SECONDS;
    let wanted = if saved.clock_running && time_scale.is_finite() && time_scale > 0.0 {
        (offline_real_ms as f64 / 1_000.0 * time_scale) as u64
    } else {
        0
    };
    let game_seconds = wanted.min(cap);
    CatchUpPlan {
        start: GameTime(saved.game_time.0 + game_seconds),
        offline_real_ms,
        game_seconds,
        capped: wanted > cap,
    }
}
