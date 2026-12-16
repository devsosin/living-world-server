//! 성장 고정 값 (밸런스 가설).

/// 승리 전투(또는 이탈 보상) 경험치 중 참가 몬스터 각자가 받는 비율 (%).
pub const MONSTER_XP_PERCENT: u64 = 50;

/// 파티 규모 경험치 배수 (D-055): 혼자(n=1)는 50%, 한 명 늘 때마다 12.5%p(= 1000분의 125 ÷ 10), 상한 150%.
pub const PARTY_XP_BASE_PERCENT: u64 = 50;
pub const PARTY_XP_STEP_PERMILLE: u64 = 125;
pub const PARTY_XP_MAX_PERCENT: u64 = 150;

/// 보스 경험치 풀 (D-093 A): 처치 횟수별 배율 (%). 첫 처치 ×1.5, 두 번째 ×0.5, 세 번째 이후 ×0.25 (회복 없음).
pub const BOSS_FIRST_KILL_PERCENT: u64 = 150;
pub const BOSS_SECOND_KILL_PERCENT: u64 = 50;
pub const BOSS_REPEAT_KILL_PERCENT: u64 = 25;

/// 보스 풀 분배 (D-092 A): 플레이어 몫 (%), 출전한 포획 몬스터가 없으면 100%. 나머지는 포획 몬스터가 균등 분할한다.
pub const BOSS_PLAYER_PERCENT: u64 = 50;
