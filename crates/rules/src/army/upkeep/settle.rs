//! 일일 정산: 급여 → 식량 → 사기 변화 → 이탈.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, MORALE_MAX, Unit, UnitKind, UnitStatus};

use super::constants::{
    FOOD_PER_MONSTER, FOOD_PER_UNIT, MORALE_ABSENT_BELOW, STARVED_DROP, UNPAID_DROP, UPKEEP_GAIN,
};
use super::morale::softened;
use crate::bond::BondEvent;
use crate::leadership::{kind_of, upkeep_gain};

/// 정산 입력.
#[derive(Debug, Clone, Copy)]
pub struct UpkeepInput<'a> {
    pub army: &'a Army,
    pub gold: u32,
    pub food: u32,
    /// 통솔(`leadership`) 숙련 단계 (없으면 0). 오르는 사기에 +1/단계.
    pub leadership: u32,
    /// 통솔 값에서 구한 `λ × s` (0~1, design/34 H-2): 용병·사병의 사기 회복을 `+5 × (1 + 0.5 λs)` 로 키운다.
    pub led: f64,
    /// 지금 게임 날짜 (일 번호). 복무 기록의 근속·체불 이력에 쓴다.
    pub day: u64,
}

/// 사기 변화 한 건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoraleChange {
    pub unit: EntityId,
    pub delta: i32,
    pub morale: u32,
    pub cause: MoraleCause,
}

/// 정산에서 사기가 변한 이유 (체불, 굶음).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoraleCause {
    Upkeep,
    Unpaid,
    Starved,
    /// 체불과 굶음이 겹쳤다.
    UnpaidAndStarved,
}

/// 정산 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct UpkeepOutcome {
    /// 이탈한 유닛을 뺀 새 부대.
    pub army: Army,
    pub gold: u32,
    pub food: u32,
    pub wage_paid: u32,
    pub food_used: u32,
    pub unpaid: Vec<EntityId>,
    pub starving: Vec<EntityId>,
    /// 유닛 순서대로의 사기 변화 (변화 없는 유닛은 없다).
    pub morale: Vec<MoraleChange>,
    /// 식량 충족(`Fed`)·굶음(`Starved`) 유대감 사건 (포획 몬스터만).
    pub bond: Vec<(EntityId, BondEvent)>,
    /// 이번에 사기가 20 미만으로 떨어진(이탈 위험) 유닛.
    pub warned: Vec<EntityId>,
    /// 사기 0 으로 부대를 떠난 유닛.
    pub deserted: Vec<Unit>,
}

/// 다음 정산에 필요한 급여·식량.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpkeepNeed {
    pub wage: u32,
    pub food: u32,
}

/// 용병의 오늘 급여: 일급, 부상이면 반액(올림).
fn wage_due(unit: &Unit) -> u32 {
    let wage = unit.upkeep.wage.unwrap_or(0);
    match (&unit.kind, unit.status) {
        (UnitKind::Mercenary, UnitStatus::Injured) => wage.div_ceil(2),
        (UnitKind::Mercenary, UnitStatus::Ready) => wage,
        _ => 0,
    }
}

fn food_due(unit: &Unit) -> u32 {
    match unit.kind {
        UnitKind::CapturedMonster { .. } => FOOD_PER_MONSTER,
        UnitKind::Mercenary | UnitKind::Soldier => FOOD_PER_UNIT,
    }
}

/// 지금 부대가 정산하면 필요한 급여·식량 (스냅샷 `upkeep_preview`).
pub fn upkeep_need(army: &Army) -> UpkeepNeed {
    UpkeepNeed {
        wage: army.units().iter().map(wage_due).sum(),
        food: army.units().iter().map(food_due).sum(),
    }
}

/// 게임 자정 정산 한 번. 급여는 앞에서부터 지불하다 모자라면 그 유닛부터 남은 용병이 체불, 식량도 같은 방식으로 굶음이다.
/// 부대가 비면 아무 일도 없다. 같은 입력이면 같은 결과다.
pub fn settle_upkeep(input: UpkeepInput<'_>) -> UpkeepOutcome {
    let mut gold = input.gold;
    let mut food = input.food;
    let (mut unpaid, mut starving) = (Vec::new(), Vec::new());
    let (mut wage_paid, mut food_used) = (0, 0);
    let mut cannot_pay = false;
    let mut cannot_feed = false;
    for unit in input.army.units() {
        let wage = wage_due(unit);
        if wage > 0 {
            if !cannot_pay && gold >= wage {
                gold -= wage;
                wage_paid += wage;
            } else {
                cannot_pay = true;
                unpaid.push(unit.id);
            }
        }
        let need = food_due(unit);
        if !cannot_feed && food >= need {
            food -= need;
            food_used += need;
        } else {
            cannot_feed = true;
            starving.push(unit.id);
        }
    }
    let mut army = input.army.clone();
    let mut morale = Vec::new();
    let mut bond = Vec::new();
    let mut warned = Vec::new();
    let mut gone = Vec::new();
    for unit in input.army.units() {
        let is_unpaid = unpaid.contains(&unit.id);
        let is_starved = starving.contains(&unit.id);
        let Some(live) = army.get_mut(unit.id) else {
            continue;
        };
        if matches!(live.kind, UnitKind::CapturedMonster { .. }) {
            bond.push((
                unit.id,
                if is_starved {
                    BondEvent::Starved
                } else {
                    BondEvent::Fed
                },
            ));
        }
        let before = live.upkeep.morale_or_default();
        let after = match (is_unpaid, is_starved) {
            (false, false) => before
                .saturating_add(
                    upkeep_gain(kind_of(&live.kind), UPKEEP_GAIN, input.led) + input.leadership,
                )
                .min(MORALE_MAX),
            (unpaid_now, starved_now) => {
                let drop = if unpaid_now { UNPAID_DROP } else { 0 }
                    + if starved_now {
                        softened(live, STARVED_DROP)
                    } else {
                        0
                    };
                before.saturating_sub(drop)
            }
        };
        live.upkeep.morale = Some(after);
        live.sheet.record_day(input.day, is_unpaid || is_starved);
        if after != before {
            morale.push(MoraleChange {
                unit: unit.id,
                delta: i32::try_from(after).unwrap_or(0) - i32::try_from(before).unwrap_or(0),
                morale: after,
                cause: cause_of((is_unpaid, is_starved)),
            });
        }
        if after == 0 {
            gone.push(unit.id);
        } else if after < MORALE_ABSENT_BELOW && before >= MORALE_ABSENT_BELOW {
            warned.push(unit.id);
        }
    }
    let deserted = gone
        .into_iter()
        .filter_map(|id| army.remove(id))
        .collect::<Vec<_>>();
    bond.retain(|(id, _)| army.contains(*id));
    UpkeepOutcome {
        army,
        gold,
        food,
        wage_paid,
        food_used,
        unpaid,
        starving,
        morale,
        bond,
        warned,
        deserted,
    }
}

/// 정산에서 사기가 변한 이유 (체불, 굶음).
fn cause_of(lapse: (bool, bool)) -> MoraleCause {
    match lapse {
        (false, false) => MoraleCause::Upkeep,
        (true, false) => MoraleCause::Unpaid,
        (false, true) => MoraleCause::Starved,
        (true, true) => MoraleCause::UnpaidAndStarved,
    }
}
