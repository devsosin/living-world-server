//! 유대감 증감과 사기 하락 보정.

use living_world_domain::unit::{Unit, UnitKind};

use super::constants::{
    BATTLE_WON_DELTA, BOND_MAX, DOWNED_DELTA, FED_DELTA, FEED_ACTION_DELTA,
    MORALE_SOFTEN_DENOMINATOR, STARVED_DELTA,
};

/// 유대감이 변하는 사건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BondEvent {
    BattleWon,
    /// 일일 정산에서 식량이 충족됐다.
    Fed,
    /// 수동 급식.
    FeedAction,
    Downed,
    Starved,
}

/// 적용 결과. `delta` 는 상한·하한에 막힌 뒤 실제 변화량이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BondChange {
    pub event: BondEvent,
    pub delta: i32,
    pub bond: u32,
}

/// 사건의 기본 변화량 (clamp 전).
pub fn bond_delta(event: BondEvent) -> i32 {
    match event {
        BondEvent::BattleWon => BATTLE_WON_DELTA,
        BondEvent::Fed => FED_DELTA,
        BondEvent::FeedAction => FEED_ACTION_DELTA,
        BondEvent::Downed => DOWNED_DELTA,
        BondEvent::Starved => STARVED_DELTA,
    }
}

/// 포획 몬스터의 유대감에 사건을 반영한다 (0~100 으로 clamp). 포획 몬스터가 아니면 `None`.
/// 이미 상한·하한이라 변화가 없으면 `delta` 가 0 인 결과를 돌려준다(호출자는 이벤트를 내지 않는다).
pub fn apply_bond_event(unit: &mut Unit, event: BondEvent) -> Option<BondChange> {
    if !matches!(unit.kind, UnitKind::CapturedMonster { .. }) {
        return None;
    }
    let before = unit.growth.bond_or_default();
    let after = before
        .saturating_add_signed(bond_delta(event))
        .min(BOND_MAX);
    unit.growth.bond = Some(after);
    Some(BondChange {
        event,
        delta: i32::try_from(after).unwrap_or(0) - i32::try_from(before).unwrap_or(0),
        bond: after,
    })
}

/// 사기 하락량에 유대감 보정 `(1 − 유대감 × 0.005)` 를 곱한다. 반올림하고, 하락이 있으면 최소 1.
/// 상승(하락 0)에는 쓰지 않는다.
pub fn soften_morale_drop(drop: u32, bond: u32) -> u32 {
    if drop == 0 {
        return 0;
    }
    let bond = u64::from(bond.min(BOND_MAX));
    let scaled = u64::from(drop) * (MORALE_SOFTEN_DENOMINATOR - bond);
    let rounded = (scaled + MORALE_SOFTEN_DENOMINATOR / 2) / MORALE_SOFTEN_DENOMINATOR;
    u32::try_from(rounded).unwrap_or(drop).max(1)
}
