//! 세력 경제: 틱마다 영토에서 식량이 나고 병력이 먹는다. 식량이 바닥나면 병력이 이탈한다.

use living_world_domain::faction::{Faction, FactionResources};
use living_world_domain::territory::Territory;

use super::constants::{
    FOOD_STOCK_PER_TROOP_CAP, FOOD_UPKEEP_DIVISOR, PRODUCTION_BASE, PRODUCTION_STABILITY_DIVISOR,
    STABILITY_RECOVERY, STARVATION_DESERT_PERCENT,
};
use super::state::Politics;

/// 모든 세력에 한 틱의 생산·소비를 적용한다.
pub(super) fn run(politics: &mut Politics) {
    let territories = politics.territories.clone();
    for faction in &mut politics.factions {
        settle(faction, production(faction, &territories));
    }
    for territory in &mut politics.territories {
        territory.shift_stability(STABILITY_RECOVERY);
    }
}

/// 세력이 통제하는 영토가 한 틱에 내는 식량.
fn production(faction: &Faction, territories: &[Territory]) -> u32 {
    territories
        .iter()
        .filter(|t| t.controller == faction.id)
        .map(|t| PRODUCTION_BASE + u32::from(t.stability) / PRODUCTION_STABILITY_DIVISOR)
        .sum()
}

fn settle(faction: &mut Faction, produced: u32) {
    let FactionResources { food, troops } = faction.resources;
    let upkeep = troops / FOOD_UPKEEP_DIVISOR;
    let available = food.saturating_add(produced);
    if available >= upkeep {
        let stock_cap = faction.troops_cap.saturating_mul(FOOD_STOCK_PER_TROOP_CAP);
        faction.resources.food = (available - upkeep).min(stock_cap);
    } else {
        faction.resources.food = 0;
        let deserters = troops * STARVATION_DESERT_PERCENT / 100;
        faction.resources.troops = troops - deserters;
    }
}
