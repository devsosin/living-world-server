//! 일일 정산·사기 수치 (design/24, 모두 밸런스 가설).

/// 정산 충족 때 오르는 사기.
pub(super) const UPKEEP_GAIN: u32 = 5;
/// 급여 체불·굶음 때 내리는 사기.
pub(super) const UNPAID_DROP: u32 = 15;
pub(super) const STARVED_DROP: u32 = 10;
/// 전투 결과로 변하는 사기.
pub(super) const BATTLE_WON_GAIN: u32 = 3;
pub(super) const BATTLE_LOST_DROP: u32 = 10;
/// 유닛당 식량: 일반 1, 포획 몬스터 2.
pub(super) const FOOD_PER_UNIT: u32 = 1;
pub(super) const FOOD_PER_MONSTER: u32 = 2;

/// 이 값 미만이면 전투에 불참하고 이탈 경고 대상이다.
pub const MORALE_ABSENT_BELOW: u32 = 20;
/// 이 값 미만이면 능력치 −25%, 70 미만이면 −10%.
pub(super) const MORALE_WEAK_BELOW: u32 = 40;
pub const MORALE_NORMAL_AT: u32 = 70;
/// 사기 효과: 능력치 배율 (%).
pub(super) const PERCENT_NORMAL: u32 = 100;
pub(super) const PERCENT_SHAKEN: u32 = 90;
pub(super) const PERCENT_WEAK: u32 = 75;
