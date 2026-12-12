//! 실제 시간의 출처. 시계가 `Instant` 를 직접 읽지 않게 해 테스트가 시간을 손으로 옮긴다.

use std::fmt::Debug;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime as WallClock, UNIX_EPOCH};

/// 단조 증가하는 실제 시간.
pub trait RealTime: Send + Sync + Debug {
    /// 만든 뒤 흐른 실제 밀리초 (줄어들지 않는다).
    fn elapsed_ms(&self) -> u64;
    /// 지금의 Unix 밀리초.
    fn unix_ms(&self) -> u64;
}

/// 운영용: `Instant` 로 흐른 시간을, 벽시계로 Unix 시각을 잰다.
#[derive(Debug)]
pub struct SystemTime {
    started: Instant,
}

impl SystemTime {
    pub fn new() -> SystemTime {
        SystemTime {
            started: Instant::now(),
        }
    }
}

impl Default for SystemTime {
    fn default() -> SystemTime {
        SystemTime::new()
    }
}

impl RealTime for SystemTime {
    fn elapsed_ms(&self) -> u64 {
        saturating_ms(self.started.elapsed().as_millis())
    }

    fn unix_ms(&self) -> u64 {
        WallClock::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| saturating_ms(elapsed.as_millis()))
    }
}

fn saturating_ms(ms: u128) -> u64 {
    u64::try_from(ms).unwrap_or(u64::MAX)
}

/// 테스트용: `advance` 로만 흐르는 손시계 (`sleep` 없이 시간을 옮긴다).
#[derive(Debug, Default)]
pub struct ManualTime {
    elapsed_ms: AtomicU64,
}

impl ManualTime {
    pub fn new() -> ManualTime {
        ManualTime::default()
    }

    /// 실제 시간을 `seconds` 초 앞으로 옮긴다.
    pub fn advance_seconds(&self, seconds: u64) {
        self.elapsed_ms
            .fetch_add(seconds.saturating_mul(1_000), Ordering::SeqCst);
    }

    /// 실제 시간을 `ms` 밀리초 앞으로 옮긴다.
    pub fn advance_ms(&self, ms: u64) {
        self.elapsed_ms.fetch_add(ms, Ordering::SeqCst);
    }
}

impl RealTime for ManualTime {
    fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms.load(Ordering::SeqCst)
    }

    fn unix_ms(&self) -> u64 {
        self.elapsed_ms()
    }
}
