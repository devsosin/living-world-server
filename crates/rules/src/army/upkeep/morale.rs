//! 사기 효과와 전투 로스터, 전투 결과의 사기 증감.

use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{MORALE_MAX, Unit, UnitKind, UnitStatus};

use super::constants::{
    BATTLE_LOST_DROP, BATTLE_WON_GAIN, MORALE_ABSENT_BELOW, MORALE_NORMAL_AT, MORALE_WEAK_BELOW,
    PERCENT_NORMAL, PERCENT_SHAKEN, PERCENT_WEAK,
};
use crate::bond::soften_morale_drop;
use crate::leadership::{defeat_morale_loss, kind_of};

/// 전투 결과가 부대 유닛 사기에 주는 영향.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleMorale {
    Won,
    Lost,
}

/// 전투에 나갈 수 있는가: 준비 상태(부상 아님), HP 가 남았고, 사기 20 이상 (design/24, D-025).
pub fn battle_ready(unit: &Unit) -> bool {
    unit.status == UnitStatus::Ready
        && unit.hp > 0
        && unit.upkeep.morale_or_default() >= MORALE_ABSENT_BELOW
}

/// 사기에 따른 공격·방어·명중 배율 (%). 70 이상 100, 40~69 90, 20~39 75. 20 미만은 불참이라 75 로 둔다(쓰이지 않는다).
pub fn morale_percent(morale: u32) -> u32 {
    if morale >= MORALE_NORMAL_AT {
        PERCENT_NORMAL
    } else if morale >= MORALE_WEAK_BELOW {
        PERCENT_SHAKEN
    } else {
        PERCENT_WEAK
    }
}

/// 사기를 반영한 전투 능력치: `attack`·`defense`·`accuracy` 에만 배율을 곱한다 (내림, 0 으로 떨어지지 않게 원래 값이 있으면 최소 1).
pub fn morale_stats(stats: Attributes, morale: u32) -> Attributes {
    let percent = morale_percent(morale);
    if percent == PERCENT_NORMAL {
        return stats;
    }
    let scale = |value: u32| match value {
        0 => 0,
        v => (v * percent / 100).max(1),
    };
    Attributes {
        attack: scale(stats.attack),
        defense: scale(stats.defense),
        accuracy: scale(stats.accuracy),
        ..stats
    }
}

/// 전투 결과를 유닛 사기에 반영하고 변화량을 돌려준다 (0 이면 변화 없음). 패배 하락에는 유대감 보정이 곱해지고, 용병·사병은 통솔 `led`(`λ × s`)만큼 줄어든다.
pub fn apply_battle_morale(unit: &mut Unit, result: BattleMorale, led: f64) -> i32 {
    let before = unit.upkeep.morale_or_default();
    let after = match result {
        BattleMorale::Won => before.saturating_add(BATTLE_WON_GAIN).min(MORALE_MAX),
        BattleMorale::Lost => before.saturating_sub(defeat_morale_loss(
            kind_of(&unit.kind),
            softened(unit, BATTLE_LOST_DROP),
            led,
        )),
    };
    unit.upkeep.morale = Some(after);
    i32::try_from(after).unwrap_or(0) - i32::try_from(before).unwrap_or(0)
}

/// 포획 몬스터의 하락량에 유대감 보정을 곱한다 (용병·사병은 그대로).
pub(super) fn softened(unit: &Unit, drop: u32) -> u32 {
    match unit.kind {
        UnitKind::CapturedMonster { .. } => soften_morale_drop(drop, unit.growth.bond_or_default()),
        UnitKind::Mercenary | UnitKind::Soldier => drop,
    }
}
