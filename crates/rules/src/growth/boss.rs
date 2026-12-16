//! 보스 경험치 풀 (D-093 A, D-092 A): 던전 보스 방 보스의 경험치는 일반 풀과 합치지 않는 별도 풀이다.
//! 파티 규모 배수·균등 분할을 적용하지 않고, 처치 횟수로 배율을 정한 뒤 플레이어 50%·포획 몬스터 50% 로 나눈다. 순수 계산이다.

use super::constants::{
    BOSS_FIRST_KILL_PERCENT, BOSS_PLAYER_PERCENT, BOSS_REPEAT_KILL_PERCENT,
    BOSS_SECOND_KILL_PERCENT,
};

/// 보스 풀을 나눈 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BossShare {
    /// 배율을 반영한 풀 전체.
    pub pool: u64,
    /// 플레이어 몫.
    pub player: u64,
    /// 출전한 포획 몬스터 한 마리의 몫 (없으면 0).
    pub each_monster: u64,
}

/// 이전 처치 횟수(`prior_kills`)에 따른 풀 배율 (%): 0 → 150, 1 → 50, 2 이상 → 25.
pub fn boss_kill_percent(prior_kills: u32) -> u64 {
    match prior_kills {
        0 => BOSS_FIRST_KILL_PERCENT,
        1 => BOSS_SECOND_KILL_PERCENT,
        _ => BOSS_REPEAT_KILL_PERCENT,
    }
}

/// 보스 풀 기본값(`base` = 던전 `boss_exp` + 보스 처치 경험치)에 처치 횟수 배율을 곱해 나눈다 (소수 버림).
/// 출전한 포획 몬스터(`monsters`)가 없으면 플레이어가 전부, 있으면 플레이어 50%·나머지 50% 를 균등 분할한다. 합은 풀을 넘지 않는다.
pub fn boss_share(base: u64, prior_kills: u32, monsters: u64) -> BossShare {
    let pool = base * boss_kill_percent(prior_kills) / 100;
    if monsters == 0 {
        return BossShare {
            pool,
            player: pool,
            each_monster: 0,
        };
    }
    let player = pool * BOSS_PLAYER_PERCENT / 100;
    BossShare {
        pool,
        player,
        each_monster: (pool - player) / monsters,
    }
}
