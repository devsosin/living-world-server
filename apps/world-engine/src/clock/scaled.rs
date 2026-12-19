//! 배속 시계: 시작 게임 시각 + 흐른 실제 시간 × 배율. 멈추지 않는다 (전투 중에도 월드 시계는 흐르고, 전투하는 캐릭터의 개인 시간만 멈춘다).

use std::sync::Arc;

use living_world_domain::time::GameTime;

use super::source::{RealTime, SystemTime};
use super::{Clock, ClockReading};

/// 게임 시각이 실제 시간에 비례해 흐르는 시계.
#[derive(Debug)]
pub struct ScaledClock {
    source: Arc<dyn RealTime>,
    time_scale: f64,
    start_game_seconds: f64,
    start_elapsed_ms: u64,
}

impl ScaledClock {
    /// 운영용: 실제 시계로 `start` 에서 출발한다.
    pub fn system(start: GameTime, time_scale: f64) -> ScaledClock {
        ScaledClock::new(Arc::new(SystemTime::new()), start, time_scale)
    }

    /// 시간 출처를 주입해 만든다 (테스트는 `ManualTime`).
    pub fn new(source: Arc<dyn RealTime>, start: GameTime, time_scale: f64) -> ScaledClock {
        ScaledClock {
            time_scale,
            start_game_seconds: start.0 as f64,
            start_elapsed_ms: source.elapsed_ms(),
            source,
        }
    }

    fn game_seconds(&self) -> f64 {
        let real_ms = self
            .source
            .elapsed_ms()
            .saturating_sub(self.start_elapsed_ms);
        self.start_game_seconds + real_ms as f64 / 1_000.0 * self.time_scale
    }
}

impl Clock for ScaledClock {
    fn now(&self) -> ClockReading {
        ClockReading {
            game_time: GameTime(self.game_seconds() as u64),
            time_scale: self.time_scale,
            server_time_ms: self.source.unix_ms(),
        }
    }
}
