//! 도메인 고정 값. 수치는 모두 밸런스 가설이다 (docs/design 참고).

use crate::stats::Stats;

/// 지휘 슬롯 상한 (DOC-2: 8 로 고정, 용병·사병·포획 몬스터 모두 1칸).
pub const ARMY_SLOT_LIMIT: usize = 8;

/// PHASE 0 레벨 상한.
pub const MAX_LEVEL: u32 = 10;

/// 레벨 N 의 시작 경험치 = `EXP_STEP * (N - 1)^2`.
pub const EXP_STEP: u64 = 50;

/// 기본 직업(모험가) 1레벨 능력치.
pub const ADVENTURER_BASE_STATS: Stats = Stats {
    max_hp: 70,
    max_mp: 22,
    attack: 8,
    defense: 4,
    accuracy: 5,
    evasion: 3,
};

/// 기본 직업(모험가) 레벨당 능력치 증가량.
pub const ADVENTURER_GROWTH_PER_LEVEL: Stats = Stats {
    max_hp: 10,
    max_mp: 6,
    attack: 2,
    defense: 1,
    accuracy: 1,
    evasion: 1,
};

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
