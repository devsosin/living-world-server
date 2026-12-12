//! 배속 시계: 시작 게임 시각 + 흐른 실제 시간 × 배율. 멈췄다 다시 갈 수 있다 (전투 중 월드 시계 정지).

use std::sync::{Arc, Mutex, MutexGuard};

use living_world_domain::time::GameTime;

use super::source::{RealTime, SystemTime};
use super::{Clock, ClockReading};

/// 게임 시각이 실제 시간에 비례해 흐르는 시계.
#[derive(Debug)]
pub struct ScaledClock {
    source: Arc<dyn RealTime>,
    time_scale: f64,
    anchor: Mutex<Anchor>,
}

impl ScaledClock {
    /// 운영용: 실제 시계로 `start` 에서 출발한다.
    pub fn system(start: GameTime, time_scale: f64) -> ScaledClock {
        ScaledClock::new(Arc::new(SystemTime::new()), start, time_scale)
    }

    /// 시간 출처를 주입해 만든다 (테스트는 `ManualTime`).
    pub fn new(source: Arc<dyn RealTime>, start: GameTime, time_scale: f64) -> ScaledClock {
        let anchor = Anchor {
            game_seconds: start.0 as f64,
            elapsed_ms: source.elapsed_ms(),
            running: true,
        };
        ScaledClock {
            source,
            time_scale,
            anchor: Mutex::new(anchor),
        }
    }

    /// 게임 시각을 멈춘다 (전투 시간은 월드 시계에 반영하지 않는다). 이미 멈췄으면 그대로.
    pub fn pause(&self) {
        let mut anchor = self.lock();
        if anchor.running {
            *anchor = self.reanchor(*anchor, false);
        }
    }

    /// 멈춘 시각에서 다시 흐르게 한다. 이미 흐르면 그대로.
    pub fn resume(&self) {
        let mut anchor = self.lock();
        if !anchor.running {
            *anchor = self.reanchor(*anchor, true);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Anchor> {
        // 값이 단순한 복사 타입이라 poison 이어도 그대로 쓸 수 있다.
        self.anchor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn game_seconds(&self, anchor: Anchor) -> f64 {
        if !anchor.running {
            return anchor.game_seconds;
        }
        let real_ms = self.source.elapsed_ms().saturating_sub(anchor.elapsed_ms);
        anchor.game_seconds + real_ms as f64 / 1_000.0 * self.time_scale
    }

    fn reanchor(&self, anchor: Anchor, running: bool) -> Anchor {
        Anchor {
            game_seconds: self.game_seconds(anchor),
            elapsed_ms: self.source.elapsed_ms(),
            running,
        }
    }
}

impl Clock for ScaledClock {
    fn pause(&self) {
        ScaledClock::pause(self);
    }

    fn resume(&self) {
        ScaledClock::resume(self);
    }

    fn now(&self) -> ClockReading {
        let anchor = *self.lock();
        ClockReading {
            game_time: GameTime(self.game_seconds(anchor) as u64),
            time_scale: self.time_scale,
            server_time_ms: self.source.unix_ms(),
        }
    }
}

/// 마지막으로 기준을 잡은 순간: 그때의 게임 초와 실제 경과 시간, 흐르는 중인지.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    game_seconds: f64,
    elapsed_ms: u64,
    running: bool,
}
