//! 성장 고정 값 (밸런스 가설).

/// 승리 전투(또는 이탈 보상) 경험치 중 참가 몬스터 각자가 받는 비율 (%).
pub const MONSTER_XP_PERCENT: u64 = 50;

/// 파티 규모 경험치 배수 (D-055): 혼자(n=1)는 50%, 한 명 늘 때마다 12.5%p(= 1000분의 125 ÷ 10), 상한 150%.
pub const PARTY_XP_BASE_PERCENT: u64 = 50;
pub const PARTY_XP_STEP_PERMILLE: u64 = 125;
pub const PARTY_XP_MAX_PERCENT: u64 = 150;
