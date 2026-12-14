//! 캐릭터 성장 고정 값 (밸런스 가설).

use crate::stats::Stats;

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

/// 캐릭터 스태미나 기본 최대치 (가설, 능력치·장비로 늘리는 규칙은 아직 없다).
pub const BASE_STAMINA_MAX: u32 = 100;
