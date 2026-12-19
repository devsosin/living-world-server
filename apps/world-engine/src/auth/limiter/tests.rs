use std::time::Duration;

use super::*;

const LIMIT: Limit = Limit {
    max: 2,
    window: Duration::from_millis(100),
};

fn ip(last: u8) -> IpAddr {
    IpAddr::from([10, 0, 0, last])
}

#[test]
fn allows_up_to_the_limit_per_address_then_resets_after_the_window() {
    let limiter = RateLimiter::new(LIMIT);
    assert!(limiter.allow(ip(1), 0));
    assert!(limiter.allow(ip(1), 10));
    assert!(!limiter.allow(ip(1), 20), "세 번째는 막힌다");
    assert!(!limiter.allow(ip(1), 99), "막힌 시도는 창을 밀지 않는다");
    assert!(limiter.allow(ip(2), 20), "다른 주소는 따로 센다");
    assert!(limiter.allow(ip(1), 100), "창이 지나면 다시 센다");
}

#[test]
fn old_windows_are_pruned_when_the_table_grows() {
    let limiter = RateLimiter::new(LIMIT);
    for n in 0..=u32::try_from(PRUNE_ABOVE).unwrap() + 1 {
        limiter.allow(IpAddr::from(n.to_be_bytes()), 0);
    }
    assert!(limiter.allow(ip(9), 1_000));
    let size = limiter.windows.lock().unwrap().len();
    assert!(size < 10, "지난 창이 치워졌다: {size}");
}
