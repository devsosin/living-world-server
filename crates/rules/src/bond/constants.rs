//! 유대감 고정 값 (밸런스 가설).

/// 유대감 범위.
pub const BOND_MIN: u32 = 0;
pub const BOND_MAX: u32 = 100;

/// 승리 전투에 참가해 끝까지 남았다.
pub(super) const BATTLE_WON_DELTA: i32 = 2;

/// 일일 정산에서 식량이 충족된 날.
pub(super) const FED_DELTA: i32 = 1;

/// 수동 급식 (`feed_unit`).
pub(super) const FEED_ACTION_DELTA: i32 = 3;

/// 쓰러짐 (HP 0).
pub(super) const DOWNED_DELTA: i32 = -3;

/// 굶은 날.
pub(super) const STARVED_DELTA: i32 = -3;

/// 사기 하락 보정: 유대감 1 당 하락량이 줄어드는 비율의 분모. 보정 = `1 − 유대감 / 200` (= 유대감 × 0.005).
pub(super) const MORALE_SOFTEN_DENOMINATOR: u64 = 200;
