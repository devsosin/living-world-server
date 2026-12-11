//! 게임 시계·달력 고정 값 (설계 기본값, open-questions 54번).

/// 게임 시계: 1분 = 60초.
pub const SECONDS_PER_MINUTE: u64 = 60;

/// 게임 시계: 1시간 = 60분.
pub const MINUTES_PER_HOUR: u64 = 60;

/// 게임 시계: 1일 = 24시간.
pub const HOURS_PER_DAY: u64 = 24;

/// 게임 달력: 1년 = 360일 (12개월 × 30일, 설계 기본값. open-questions 54번).
pub const DAYS_PER_YEAR: u64 = 360;

/// 게임 달력: GameTime 0 이 가리키는 제국력 연도.
pub const EPOCH_YEAR: u64 = 1;
