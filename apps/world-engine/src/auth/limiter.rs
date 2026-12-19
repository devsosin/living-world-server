//! IP 별 시도 제한: 고정 창 안에서 `max` 번까지. 메모리에만 두므로 재시작하면 비워진다 (남용 방지용이고 계정 보안의 근거가 아니다).

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;

use super::constants::Limit;

/// 이 수를 넘게 쌓이면 지난 창을 치운다 (주소를 바꿔 가며 메모리를 채우는 것을 막는다).
const PRUNE_ABOVE: usize = 4_096;

#[derive(Debug, Clone, Copy)]
struct Window {
    started_ms: u64,
    count: u32,
}

/// 주소별 시도 횟수 장부.
#[derive(Debug)]
pub struct RateLimiter {
    limit: Limit,
    windows: Mutex<HashMap<IpAddr, Window>>,
}

impl RateLimiter {
    pub fn new(limit: Limit) -> RateLimiter {
        RateLimiter {
            limit,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// 시도 하나를 센다. 한도를 넘었으면 `false` (넘은 시도는 창을 밀지 않는다).
    pub fn allow(&self, ip: IpAddr, now_ms: u64) -> bool {
        let window_ms = u64::try_from(self.limit.window.as_millis()).unwrap_or(u64::MAX);
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if windows.len() > PRUNE_ABOVE {
            windows.retain(|_, window| now_ms.saturating_sub(window.started_ms) < window_ms);
        }
        let window = windows.entry(ip).or_insert(Window {
            started_ms: now_ms,
            count: 0,
        });
        if now_ms.saturating_sub(window.started_ms) >= window_ms {
            *window = Window {
                started_ms: now_ms,
                count: 0,
            };
        }
        if window.count >= self.limit.max {
            return false;
        }
        window.count += 1;
        true
    }
}

#[cfg(test)]
mod tests;
