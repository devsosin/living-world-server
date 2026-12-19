//! 인증 상수 (수명·시도 제한). 값은 가설이라 운영하며 조정한다.

use std::time::Duration;

/// 세션 수명: 마지막 사용으로부터 30일 (D-183, 슬라이딩).
pub const SESSION_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1_000;

/// 세션을 쓸 때마다 만료를 밀면 요청마다 쓰기가 생긴다: 마지막 갱신으로부터 이만큼 지났을 때만 민다.
pub const SESSION_SLIDE_AFTER_MS: u64 = 60 * 60 * 1_000;

/// IP 하나가 계정(게스트)을 만들 수 있는 횟수와 창.
pub const GUEST_LIMIT: Limit = Limit {
    max: 10,
    window: Duration::from_secs(60 * 60),
};

/// IP 하나가 복구 코드를 시도할 수 있는 횟수와 창 (성공·실패 모두 센다).
pub const RECOVER_LIMIT: Limit = Limit {
    max: 10,
    window: Duration::from_secs(15 * 60),
};

/// 동시에 돌릴 수 있는 느린 해시(argon2) 수. 메모리를 많이 쓰는 해시가 한꺼번에 몰려 엔진을 누르지 않게 한다.
pub const MAX_CONCURRENT_HASHES: usize = 4;

/// 창 안에서 허용하는 시도 횟수.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    pub max: u32,
    pub window: Duration,
}
