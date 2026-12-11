//! 월드 시계.

use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

/// 서버 단일 시계. 클라이언트는 `server_time_ms` 이후 흐른 실제 시간에 `time_scale` 을 곱해 표시한다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldClock {
    /// `server_time_ms` 시점의 게임 시각(게임 초).
    pub game_time_seconds: GameTime,
    /// 실제 1초당 게임 초 (기본 6 = 실제 10초가 게임 1분).
    pub time_scale: f64,
    /// 위 값을 읽은 서버 시각 (Unix 밀리초).
    pub server_time_ms: u64,
}
