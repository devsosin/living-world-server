//! 전투 기록 고정 값 (design/31, D-096 A). 크기·기간은 가설이고 실측으로 고친다.

/// 캐릭터당 보관하는 최근 일반 전투 수.
pub const RETAIN_NORMAL: u32 = 20;
/// 캐릭터당 보호 슬롯 수 (보스·던전 보스 방·대규모).
pub const RETAIN_PROTECTED: u32 = 10;
/// 기록을 보관하는 기간 (실시간 일).
pub const RETAIN_DAYS: u64 = 90;
/// 하루의 밀리초.
pub const DAY_MS: i64 = 86_400_000;
/// 만료 기록을 지우는 간격(초).
pub const PRUNE_INTERVAL_SECONDS: u64 = 86_400;

/// 이 수 이상의 유닛이 있는 전투는 보호 슬롯 대상 (대규모).
pub const HIGHLIGHT_UNITS: usize = 50;

/// 압축한 본문 한 건의 상한(바이트). 넘으면 저장하지 않고 `replay_available: false` 로 끝낸다.
pub const MAX_RECORD_BYTES: usize = 2 * 1024 * 1024;
/// zstd 압축 수준 (전투가 끝날 때 한 번 쓰므로 보통 수준이면 충분하다).
pub const ZSTD_LEVEL: i32 = 3;

/// 기록 목록 한 쪽의 기본·최대 크기.
pub const DEFAULT_LIST_LIMIT: u32 = 20;
pub const MAX_LIST_LIMIT: u32 = 50;
