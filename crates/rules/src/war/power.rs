//! 유효 전력: 병력 × 병종 × 상성 × 지형 × 사기 × 보급 × 태세 × 플레이어 보정. 정수 천분율 계산이다.

use living_world_domain::map::Terrain;

use super::constants::{
    MAX_BOOST_PERCENT, MORALE_MAX, MORALE_POWER_FLOOR, PERMILLE, PRESS_POWER, UNSUPPLIED_POWER,
    class_base, matchup, terrain_cavalry, terrain_defense,
};
use super::types::{SideOrders, Squad, Stance, UnitClass, WarSide};

/// 상대 편의 병종 구성 (싸울 병력 기준).
struct ClassMix {
    troops: [(UnitClass, u64); 3],
    total: u64,
}

impl ClassMix {
    fn of(side: &WarSide) -> ClassMix {
        let mut troops = [
            (UnitClass::Infantry, 0),
            (UnitClass::Archer, 0),
            (UnitClass::Cavalry, 0),
        ];
        for squad in side.squads.iter().filter(|squad| squad.is_active()) {
            for entry in &mut troops {
                if entry.0 == squad.class {
                    entry.1 += u64::from(squad.troops);
                }
            }
        }
        let total = troops.iter().map(|entry| entry.1).sum();
        ClassMix { troops, total }
    }

    /// 이 병종이 상대 구성에게 받는 평균 상성 비율 (상대가 없으면 1.0).
    fn matchup_for(&self, class: UnitClass) -> u64 {
        if self.total == 0 {
            return PERMILLE;
        }
        let weighted: u64 = self
            .troops
            .iter()
            .map(|&(enemy, troops)| troops * matchup(class, enemy))
            .sum();
        weighted / self.total
    }
}

/// 한 편의 유효 전력 합. `defending` 이면 지형 방어 보너스를 받는다.
pub(super) fn side_power(
    side: &WarSide,
    enemy: &WarSide,
    terrain: Terrain,
    defending: bool,
    orders: SideOrders,
) -> u64 {
    let mix = ClassMix::of(enemy);
    side.squads
        .iter()
        .filter(|squad| squad.is_active())
        .map(|squad| squad_power(squad, &mix, terrain, defending, orders))
        .sum()
}

/// 분대 하나의 유효 전력.
fn squad_power(
    squad: &Squad,
    mix: &ClassMix,
    terrain: Terrain,
    defending: bool,
    orders: SideOrders,
) -> u64 {
    let mut power = u64::from(squad.troops);
    power = scale(power, class_base(squad.class));
    power = scale(power, mix.matchup_for(squad.class));
    if defending {
        power = scale(power, terrain_defense(terrain));
    }
    if squad.class == UnitClass::Cavalry {
        power = scale(power, terrain_cavalry(terrain));
    }
    power = scale(power, morale_factor(squad.morale));
    if !squad.supplied {
        power = scale(power, UNSUPPLIED_POWER);
    }
    if orders.stance == Stance::Press {
        power = scale(power, PRESS_POWER);
    }
    scale(
        power,
        PERMILLE + u64::from(orders.boost_percent.min(MAX_BOOST_PERCENT)) * 10,
    )
}

/// 사기에 따른 전력 비율: 0 이면 `MORALE_POWER_FLOOR`, 가득이면 1.0.
fn morale_factor(morale: u32) -> u64 {
    let morale = u64::from(morale.min(MORALE_MAX));
    MORALE_POWER_FLOOR + (PERMILLE - MORALE_POWER_FLOOR) * morale / u64::from(MORALE_MAX)
}

/// `value × permille ÷ 1000`.
pub(super) fn scale(value: u64, permille: u64) -> u64 {
    value * permille / PERMILLE
}
