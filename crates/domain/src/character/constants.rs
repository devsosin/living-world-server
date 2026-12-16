//! 캐릭터 성장 고정 값 (밸런스 가설).

use crate::attributes::Attributes;

/// PHASE 0 레벨 상한.
pub const MAX_LEVEL: u32 = 10;

/// 레벨 N 의 시작 경험치 = `EXP_STEP * (N - 1)^2`.
pub const EXP_STEP: u64 = 50;

/// 기본 직업(모험가) 1레벨 능력치.
pub const ADVENTURER_BASE_STATS: Attributes = Attributes {
    max_hp: 70,
    max_mp: 22,
    attack: 8,
    defense: 4,
    accuracy: 5,
    evasion: 3,
};

/// 기본 직업(모험가) 레벨당 능력치 증가량.
pub const ADVENTURER_GROWTH_PER_LEVEL: Attributes = Attributes {
    max_hp: 10,
    max_mp: 6,
    attack: 2,
    defense: 1,
    accuracy: 1,
    evasion: 1,
};

/// 캐릭터 스태미나 기본 최대치 (가설, 능력치·장비로 늘리는 규칙은 아직 없다).
pub const BASE_STAMINA_MAX: u32 = 100;

/// 기본 직업 1레벨 능력치와 레벨당 증가량 (design/21, 가설): HP/MP/공격/방어/명중/회피.
pub const WARRIOR_BASE_STATS: Attributes = stats(85, 14, 9, 6, 4, 2);
pub const WARRIOR_GROWTH_PER_LEVEL: Attributes = stats(12, 3, 2, 2, 1, 0);
pub const MAGE_BASE_STATS: Attributes = stats(55, 40, 6, 2, 5, 3);
pub const MAGE_GROWTH_PER_LEVEL: Attributes = stats(7, 9, 2, 0, 1, 1);
pub const SCOUT_BASE_STATS: Attributes = stats(65, 24, 7, 3, 8, 6);
pub const SCOUT_GROWTH_PER_LEVEL: Attributes = stats(9, 5, 2, 1, 1, 2);
pub const RANGER_BASE_STATS: Attributes = stats(70, 20, 8, 3, 8, 4);
pub const RANGER_GROWTH_PER_LEVEL: Attributes = stats(9, 4, 2, 1, 2, 1);

const fn stats(
    hp: u32,
    mp: u32,
    attack: u32,
    defense: u32,
    accuracy: u32,
    evasion: u32,
) -> Attributes {
    Attributes {
        max_hp: hp,
        max_mp: mp,
        attack,
        defense,
        accuracy,
        evasion,
    }
}
