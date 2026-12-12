//! 월드 시계 접점. 실제 시계(배속·시간 진행·도착 확정)는 server#14 가 이 trait 을 구현한다.

mod frozen;

use std::fmt::Debug;

use living_world_domain::time::GameTime;

pub use frozen::FrozenClock;

/// 한 시점에 읽은 시계 값.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockReading {
    /// 읽은 시점의 게임 시각(게임 초).
    pub game_time: GameTime,
    /// 실제 1초당 게임 초.
    pub time_scale: f64,
    /// 읽은 서버 시각(Unix 밀리초).
    pub server_time_ms: u64,
}

/// 월드 시계. 상태를 바꾸는 코드는 시각을 이 trait 으로만 얻는다.
pub trait Clock: Send + Sync + Debug {
    fn now(&self) -> ClockReading;
}
