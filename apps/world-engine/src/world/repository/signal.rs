//! 클라이언트 신호 (design/34 D-144): 접속 중인지를 서버가 판정하는 표식.
//!
//! 신호는 월드 요청(스냅샷·행동·이벤트·미리보기·전투 입력)이 오거나 WebSocket 프레임(pong 포함)이 올 때마다 남는다.
//! **접속 = 마지막 신호가 120초 이내.** 수련·단련은 접속 중의 활동만 센다. 이동은 신호가 덮은 구간과 겹친 시간만 센다.
//! 월드 액터와 요청 경계가 같은 손잡이를 복제해 쓴다 (신호를 남기려고 액터를 거치지 않는다).

use std::sync::{Arc, Mutex, MutexGuard};

use living_world_domain::time::GameTime;

use crate::clock::Clock;

/// 마지막 신호 뒤로 접속으로 보는 시간 (초).
pub const CONNECTED_SECONDS: u64 = 120;

/// 겹침 계산을 위해 기억하는 접속 구간 수 (오래된 것부터 버린다).
const SPAN_LIMIT: usize = 256;

/// 신호 기록 하나. 복제해도 같은 기록을 가리킨다.
#[derive(Debug, Clone, Default)]
pub struct ClientSignal {
    /// `None` 이면 추적하지 않는다 (직접 만든 시험·헤드리스 월드): 늘 접속 중으로 본다.
    tracked: Option<Arc<Tracked>>,
}

#[derive(Debug)]
struct Tracked {
    clock: Arc<dyn Clock>,
    log: Mutex<Log>,
}

#[derive(Debug, Default)]
struct Log {
    /// 마지막 신호의 서버 시각 (Unix 밀리초).
    last_ms: Option<u64>,
    /// 신호가 덮은 접속 구간 (게임 초, 시작 순, 서로 겹치지 않는다).
    spans: Vec<(u64, u64)>,
}

impl ClientSignal {
    /// 추적을 켠 기록 (아직 신호가 없으니 접속이 아니다).
    pub fn tracked(clock: Arc<dyn Clock>) -> ClientSignal {
        ClientSignal {
            tracked: Some(Arc::new(Tracked {
                clock,
                log: Mutex::new(Log::default()),
            })),
        }
    }

    /// 클라이언트 신호를 남긴다.
    pub fn touch(&self) {
        let Some(tracked) = &self.tracked else {
            return;
        };
        let reading = tracked.clock.now();
        let start = reading.game_time.0;
        let width = (CONNECTED_SECONDS as f64 * reading.time_scale).ceil() as u64;
        let mut log = lock(&tracked.log);
        log.last_ms = Some(reading.server_time_ms);
        extend(&mut log.spans, start, start.saturating_add(width));
    }

    /// 지금 접속 중인가 (추적하지 않으면 늘 참).
    pub fn connected(&self) -> bool {
        self.silent_seconds() <= CONNECTED_SECONDS
    }

    /// 마지막 신호 뒤로 지난 실제 초 (추적하지 않으면 0, 신호가 한 번도 없으면 최대값).
    pub fn silent_seconds(&self) -> u64 {
        let Some(tracked) = &self.tracked else {
            return 0;
        };
        match lock(&tracked.log).last_ms {
            Some(last) => tracked.clock.now().server_time_ms.saturating_sub(last) / 1_000,
            None => u64::MAX,
        }
    }

    /// 게임 구간 `[from, to)` 중 접속 구간과 겹친 초 (추적하지 않으면 구간 전체).
    pub fn connected_seconds(&self, from: GameTime, to: GameTime) -> u64 {
        let Some(tracked) = &self.tracked else {
            return to.0.saturating_sub(from.0);
        };
        lock(&tracked.log)
            .spans
            .iter()
            .map(|&(start, end)| end.min(to.0).saturating_sub(start.max(from.0)))
            .sum()
    }
}

/// 구간을 더하고 닿는 구간은 합친다.
fn extend(spans: &mut Vec<(u64, u64)>, start: u64, end: u64) {
    match spans.last_mut() {
        Some(last) if start <= last.1 => last.1 = last.1.max(end),
        _ => {
            spans.push((start, end));
            if spans.len() > SPAN_LIMIT {
                spans.remove(0);
            }
        }
    }
}

fn lock(log: &Mutex<Log>) -> MutexGuard<'_, Log> {
    log.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{ManualTime, ScaledClock};

    fn clock() -> (Arc<ManualTime>, Arc<dyn Clock>) {
        let time = Arc::new(ManualTime::new());
        let clock: Arc<dyn Clock> = Arc::new(ScaledClock::new(time.clone(), GameTime(0), 6.0));
        (time, clock)
    }

    #[test]
    fn an_untracked_signal_is_always_connected() {
        let signal = ClientSignal::default();
        assert!(signal.connected());
        assert_eq!(signal.connected_seconds(GameTime(10), GameTime(70)), 60);
    }

    #[test]
    fn connected_means_a_signal_within_120_seconds() {
        let (time, clock) = clock();
        let signal = ClientSignal::tracked(clock);
        assert!(!signal.connected(), "신호가 없으면 접속이 아니다");
        signal.touch();
        assert!(signal.connected());
        time.advance_ms(120_000);
        assert!(signal.connected());
        time.advance_ms(2_000);
        assert!(!signal.connected());
        signal.touch();
        assert!(signal.connected());
    }

    #[test]
    fn spans_cover_the_signal_window_and_merge_when_they_touch() {
        let (time, clock) = clock();
        let signal = ClientSignal::tracked(clock);
        signal.touch();
        // 120 초 × 6배속 = 720 게임 초가 덮인다.
        assert_eq!(signal.connected_seconds(GameTime(0), GameTime(10_000)), 720);
        time.advance_ms(60_000);
        signal.touch();
        assert_eq!(
            signal.connected_seconds(GameTime(0), GameTime(10_000)),
            1_080
        );
        // 끊긴 뒤 한참 있다가 다시 신호: 사이는 접속이 아니다.
        time.advance_ms(600_000);
        signal.touch();
        assert_eq!(
            signal.connected_seconds(GameTime(0), GameTime(100_000)),
            1_800
        );
        assert_eq!(
            signal.connected_seconds(GameTime(2_000), GameTime(3_000)),
            0
        );
    }
}
