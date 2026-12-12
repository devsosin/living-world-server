//! 멈춰 있는 시계: 게임 시각을 직접 정한다. PHASE 0 의 시계(server#14) 전까지의 기본 구현이자 테스트용.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use living_world_domain::time::GameTime;

use super::{Clock, ClockReading};

/// 기본 배속: 실제 10초 = 게임 1분 (design/04).
pub const DEFAULT_TIME_SCALE: f64 = 6.0;

/// 게임 시각이 `set` 으로만 움직이는 시계.
#[derive(Debug)]
pub struct FrozenClock {
    game_seconds: AtomicU64,
    time_scale: f64,
}

impl FrozenClock {
    pub fn new(start: GameTime) -> FrozenClock {
        FrozenClock {
            game_seconds: AtomicU64::new(start.0),
            time_scale: DEFAULT_TIME_SCALE,
        }
    }

    /// 게임 시각을 옮긴다 (테스트에서 시간 경과를 흉내 낼 때).
    pub fn set(&self, time: GameTime) {
        self.game_seconds.store(time.0, Ordering::SeqCst);
    }
}

impl Clock for FrozenClock {
    fn now(&self) -> ClockReading {
        let server_time_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            });
        ClockReading {
            game_time: GameTime(self.game_seconds.load(Ordering::SeqCst)),
            time_scale: self.time_scale,
            server_time_ms,
        }
    }
}
