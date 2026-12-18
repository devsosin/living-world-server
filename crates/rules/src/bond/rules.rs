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

/// 포획 몬스터의 유대감 상승에 통솔 보너스를 곱해 반영한다 (design/34 H-2: `+20% × λs`). 상승 폭이 작아 올림 없이는 효과가 사라지므로,
/// 곱해진 몫의 소수부는 `roll`(0 이상 1 미만, 호출자가 재생해도 같은 값으로 정한다)로 올림 여부를 정한다: 기댓값이 정확히 `factor` 배다.
/// 하락(음수)에는 쓰지 않는다. 포획 몬스터가 아니면 `None`.
pub fn apply_bond_event_boosted(
    unit: &mut Unit,
    event: BondEvent,
    factor: f64,
    roll: f64,
) -> Option<BondChange> {
    if !matches!(unit.kind, UnitKind::CapturedMonster { .. }) {
        return None;
    }
    let base = bond_delta(event);
    let delta = if base > 0 {
        base + (f64::from(base) * (factor - 1.0).max(0.0) + roll.clamp(0.0, 0.999_999)).floor()
            as i32
    } else {
        base
    };
    let before = unit.growth.bond_or_default();
    let after = before.saturating_add_signed(delta).min(BOND_MAX);
    unit.growth.bond = Some(after);
    Some(BondChange {
        event,
        delta: i32::try_from(after).unwrap_or(0) - i32::try_from(before).unwrap_or(0),
        bond: after,
    })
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
